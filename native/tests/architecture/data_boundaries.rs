#[path = "storage_api.rs"]
mod storage_api;
use storage_api::storage_json_api;

use std::{collections::BTreeMap, fs, path::Path};
use syn::{
    ext::IdentExt,
    visit::{self, Visit},
    Item,
};

// Scan the module declarations so an out-of-line #[cfg(test)] module is also excluded.
type Modules = BTreeMap<String, Vec<Item>>;

fn test_only(item: &Item) -> bool {
    let attrs = match item {
        Item::Mod(item) => &item.attrs,
        Item::Fn(item) => &item.attrs,
        Item::Use(item) => &item.attrs,
        Item::Impl(item) => &item.attrs,
        Item::Struct(item) => &item.attrs,
        Item::Enum(item) => &item.attrs,
        Item::Type(item) => &item.attrs,
        Item::Const(item) => &item.attrs,
        Item::Static(item) => &item.attrs,
        Item::Trait(item) => &item.attrs,
        Item::Macro(item) => &item.attrs,
        Item::ExternCrate(item) => &item.attrs,
        _ => return false,
    };
    test_attrs(attrs)
}

fn test_attrs(attrs: &[syn::Attribute]) -> bool {
    fn requires_test(meta: syn::Meta) -> bool {
        use syn::{punctuated::Punctuated, Meta, Token};
        if meta.path().is_ident("test") {
            return true;
        }
        let Meta::List(list) = meta else { return false };
        let Ok(terms) = list.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)
        else {
            return false;
        };
        (list.path.is_ident("all") && terms.iter().cloned().any(requires_test))
            || (list.path.is_ident("any") && terms.into_iter().all(requires_test))
    }
    attrs.iter().any(|attr| {
        attr.path().is_ident("test")
            || (attr.path().is_ident("cfg") && attr.parse_args().is_ok_and(requires_test))
    })
}

pub(super) struct CrateUse<'a> {
    name: &'a str,
    production_only: bool,
    found: bool,
}

impl<'a> CrateUse<'a> {
    pub(super) fn in_items(items: &[Item], name: &'a str, production_only: bool) -> bool {
        let mut check = Self {
            name,
            production_only,
            found: false,
        };
        for item in items {
            check.visit_item(item);
        }
        check.found
    }
}

impl<'ast> Visit<'ast> for CrateUse<'_> {
    fn visit_item(&mut self, item: &'ast Item) {
        if !self.production_only || !test_only(item) {
            visit::visit_item(self, item);
        }
    }
    fn visit_impl_item_fn(&mut self, item: &'ast syn::ImplItemFn) {
        if !self.production_only || !test_attrs(&item.attrs) {
            visit::visit_impl_item_fn(self, item);
        }
    }
    fn visit_path(&mut self, path: &'ast syn::Path) {
        self.found |= path
            .segments
            .first()
            .is_some_and(|part| part.ident.unraw() == self.name);
        visit::visit_path(self, path);
    }
    fn visit_item_use(&mut self, item: &'ast syn::ItemUse) {
        self.found |= super::imports(&item.tree)
            .iter()
            .any(|(path, _)| path.first().is_some_and(|root| root == self.name));
    }
    fn visit_item_extern_crate(&mut self, item: &'ast syn::ItemExternCrate) {
        self.found |= item.ident.unraw() == self.name;
    }
    fn visit_macro(&mut self, item: &'ast syn::Macro) {
        fn contains_path(tokens: proc_macro2::TokenStream, name: &str) -> bool {
            use proc_macro2::TokenTree;
            let mut tokens = tokens.into_iter().peekable();
            while let Some(token) = tokens.next() {
                match token {
                    TokenTree::Ident(ident)
                        if ident.unraw() == name
                            && matches!(tokens.peek(), Some(TokenTree::Punct(colon)) if colon.as_char() == ':' && colon.spacing() == proc_macro2::Spacing::Joint) =>
                    {
                        return true
                    }
                    TokenTree::Group(group) if contains_path(group.stream(), name) => return true,
                    _ => {}
                }
            }
            false
        }
        self.found |= contains_path(item.tokens.clone(), self.name);
        self.visit_path(&item.path);
    }
}

fn read_module(path: &Path) -> Vec<Item> {
    let source = fs::read_to_string(path).unwrap_or_else(|err| panic!("{}: {err}", path.display()));
    let file = syn::parse_file(&source).unwrap();
    if test_attrs(&file.attrs) {
        Vec::new()
    } else {
        file.items
    }
}

fn collect_modules(directory: &Path, module: String, items: Vec<Item>, modules: &mut Modules) {
    let mut own = Vec::new();
    for item in items.into_iter().filter(|item| !test_only(item)) {
        if let Item::Mod(child) = item {
            let folder = directory.join(child.ident.unraw().to_string());
            let children = child.content.map_or_else(
                || {
                    let file = child
                        .attrs
                        .iter()
                        .find(|attr| attr.path().is_ident("path"))
                        .map(|attr| match &attr.meta {
                            syn::Meta::NameValue(meta) => match &meta.value {
                                syn::Expr::Lit(expr) => match &expr.lit {
                                    syn::Lit::Str(path) => directory.join(path.value()),
                                    _ => panic!("expected string in #[path]"),
                                },
                                _ => panic!("expected literal in #[path]"),
                            },
                            _ => panic!("expected #[path = ...]"),
                        })
                        .unwrap_or_else(|| folder.with_extension("rs"));
                    read_module(&if file.exists() {
                        file
                    } else {
                        folder.join("mod.rs")
                    })
                },
                |(_, items)| items,
            );
            collect_modules(
                &folder,
                format!("{module}::{}", child.ident),
                children,
                modules,
            );
        } else {
            own.push(item);
        }
    }
    modules.insert(module, own);
}

fn modules(root: &Path, layer: &str) -> Modules {
    let mut result = Modules::new();
    let dir = root.join(layer);
    collect_modules(
        &dir,
        layer.into(),
        read_module(&dir.join("mod.rs")),
        &mut result,
    );
    result
}

#[test]
fn storage_api_does_not_expose_json_values() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let exposed = storage_json_api(&modules(&root, "storage"));
    assert!(
        exposed.is_empty(),
        "return typed storage results: {exposed:?}"
    );
}

#[test]
fn domain_json_dependencies_match_the_remaining_exceptions() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let actual: std::collections::BTreeSet<_> = modules(&root, "domain")
        .into_iter()
        .filter_map(|(module, items)| {
            CrateUse::in_items(&items, "serde_json", true).then_some(module)
        })
        .collect();
    let expected = include_str!("json_exceptions.txt")
        .lines()
        .map(str::to_owned)
        .collect();
    let new: Vec<_> = actual.difference(&expected).collect();
    let stale: Vec<_> = expected.difference(&actual).collect();
    assert!(
        new.is_empty() && stale.is_empty(),
        "new JSON boundary violations: {new:?}\nremove resolved exceptions: {stale:?}"
    );
}

#[test]
fn storage_checks_signatures_including_nested_aliases_but_allows_internal_json() {
    let dir = tempfile::tempdir().unwrap();
    let storage = dir.path().join("storage");
    fs::create_dir(&storage).unwrap();
    fs::write(
        storage.join("mod.rs"),
        r#"
        use serde_json as wire;
        use wire::Value as Raw;
        type Rows = Vec<Raw>;
        pub(crate) use serde_json::Value as Exported;
        mod chats;
    "#,
    )
    .unwrap();
    fs::write(
        storage.join("chats.rs"),
        r#"
        use super::Rows as Records;
        struct Value;
        struct Internal;
        impl Internal { pub fn load(&self) -> Records { unimplemented!() } }
        pub(crate) struct Chats(pub(super) Records);
        impl Chats {
            pub fn echo<Records>(&self, value: Records) -> Records { value }
            pub fn load(&self) -> Result<Option<Records>, ()> { unimplemented!() }
            pub(super) fn save(&self, _: &Records) {}
            pub(in crate::storage) fn read(&self) -> Records { unimplemented!() }
            pub fn count(&self) -> usize { let _: Option<serde_json::Value> = None; 0 }
            #[cfg(test)] pub fn fixture(&self) -> Records { unimplemented!() }
        }
        pub(crate) fn update(_: impl FnMut(&Records)) {}
        pub(crate) struct Projection { pub metadata: Option<super::Raw> }
        impl std::ops::Deref for Projection { type Target = super::Raw; fn deref(&self) -> &Self::Target { todo!() } }
        pub(crate) enum Response { Typed, Raw(super::Raw) }
        pub(crate) trait Read { fn rows() -> Records; }
        pub(crate) struct Typed { pub value: Option<Value> }
    "#,
    )
    .unwrap();
    let violations = storage_json_api(&modules(dir.path(), "storage"));
    assert_eq!(
        violations,
        [
            "storage::Exported",
            "storage::chats::Chats::load",
            "storage::chats::Projection::Target",
            "storage::chats::Projection::metadata",
            "storage::chats::Read::rows",
            "storage::chats::Response::Raw",
            "storage::chats::update"
        ]
        .into_iter()
        .map(str::to_owned)
        .collect()
    );
}

#[test]
fn domain_json_check_excludes_test_only_items_and_modules() {
    let dir = tempfile::tempdir().unwrap();
    let domain = dir.path().join("domain");
    fs::create_dir(&domain).unwrap();
    fs::write(
        domain.join("mod.rs"),
        r#"
        #[cfg(test)] mod fixtures;
        #[test] fn round_trip() { serde_json::json!({}); }
        #[cfg(test)] use serde_json::Value;
        struct Bot;
        impl Bot { #[cfg(test)] fn saved() -> serde_json::Value { unimplemented!() } }
        mod live { fn decode() { consume!(r#serde_json::Value::Null); } }
    "#,
    )
    .unwrap();
    fs::write(
        domain.join("fixtures.rs"),
        "pub fn load() -> serde_json::Value { todo!() }",
    )
    .unwrap();
    let found: Vec<_> = modules(dir.path(), "domain")
        .into_iter()
        .filter_map(|(name, items)| CrateUse::in_items(&items, "serde_json", true).then_some(name))
        .collect();
    assert_eq!(found, ["domain::live"]);
}

#[test]
fn sqlite_is_confined_to_storage_including_when_the_cli_uses_an_alias() {
    let root = tempfile::tempdir().unwrap();
    for folder in ["bin/tool", "modules/bots", "storage"] {
        fs::create_dir_all(root.path().join(folder)).unwrap();
    }
    let write = |path: &str, source: &str| fs::write(root.path().join(path), source).unwrap();
    write("storage/mod.rs", "use rusqlite as db;");
    write("modules/bots/mod.rs", "const LABEL: &str = \"rusqlite\";");
    write("bin/tool/main.rs", "use {rusqlite as db};");
    assert_eq!(super::dependency_errors(root.path(), "").len(), 1);
    write("bin/tool/main.rs", "fn main() {}");
    assert!(super::dependency_errors(root.path(), "").is_empty());
    for source in [
        "extern crate rusqlite as db;",
        "fn open() { ::rusqlite::Connection::open_in_memory(); }",
        "fn open() { run!(r#rusqlite::params![]); }",
    ] {
        write("modules/bots/mod.rs", source);
        assert_eq!(
            super::dependency_errors(root.path(), "").len(),
            1,
            "{source}"
        );
    }
}
