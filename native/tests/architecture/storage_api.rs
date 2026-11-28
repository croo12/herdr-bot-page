use super::{test_attrs, Modules};
use crate::imports;
use std::collections::{BTreeMap, BTreeSet};
use syn::{
    ext::IdentExt,
    visit::{self, Visit},
    Item, Type, Visibility,
};

// Track imports and type aliases so an unrelated type named Value is allowed and a renamed
// serde_json::Value is still recognized. Private fields of nominal result types stay opaque.
#[derive(Default)]
struct Names {
    imports: BTreeMap<String, String>,
    globs: BTreeMap<String, Vec<String>>,
    json_types: BTreeSet<String>,
    declared_types: BTreeSet<String>,
    exported_imports: BTreeSet<String>,
}

fn import_path(module: &str, path: &str) -> String {
    let mut scope = module;
    let mut parts = path.split("::").peekable();
    match parts.peek() {
        Some(&"crate") => {
            parts.next();
            scope = "";
        }
        Some(&"self") => {
            parts.next();
        }
        Some(&"super") => {
            while parts.next_if_eq(&"super").is_some() {
                scope = scope.rsplit_once("::").map_or("", |(parent, _)| parent);
            }
        }
        _ => return path.to_owned(),
    }
    std::iter::once(scope)
        .chain(parts)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("::")
}

impl Names {
    fn add_use(&mut self, module: &str, item: &syn::ItemUse) {
        for (mut path, binding) in imports(&item.tree) {
            if binding == "*" {
                path.pop();
                self.globs
                    .entry(module.into())
                    .or_default()
                    .push(import_path(module, &path.join("::")));
            } else {
                self.imports.insert(
                    format!("{module}::{binding}"),
                    import_path(module, &path.join("::")),
                );
            }
            if outside_storage(&item.vis, module) {
                let name = if binding == "*" { "Value" } else { &binding };
                self.exported_imports.insert(format!("{module}::{name}"));
            }
        }
    }

    fn is_json(&self, path: &str, seen: &mut BTreeSet<String>) -> bool {
        if self.json_types.contains(path) {
            return true;
        }
        if self.declared_types.contains(path) {
            return false;
        }
        if !seen.insert(path.to_owned()) {
            return false;
        }
        let mut prefix = path;
        loop {
            if let Some(target) = self.imports.get(prefix) {
                return self.is_json(&format!("{target}{}", &path[prefix.len()..]), seen);
            }
            let Some((parent, _)) = prefix.rsplit_once("::") else {
                break;
            };
            prefix = parent;
        }
        path.rsplit_once("::").is_some_and(|(module, name)| {
            self.globs
                .get(module)
                .into_iter()
                .flatten()
                .any(|origin| self.is_json(&format!("{origin}::{name}"), seen))
        })
    }

    fn collect(modules: &Modules) -> Self {
        let mut names = Self::default();
        names.json_types.extend([
            "serde_json::Value".into(),
            "serde_json::value::Value".into(),
        ]);
        let mut aliases = Vec::new();
        for (module, items) in modules {
            for item in items {
                match item {
                    Item::Use(item) => names.add_use(module, item),
                    Item::ExternCrate(item) => {
                        if let Some((_, alias)) = &item.rename {
                            names
                                .imports
                                .insert(format!("{module}::{alias}"), item.ident.to_string());
                        }
                    }
                    Item::Type(item) => {
                        names
                            .declared_types
                            .insert(format!("{module}::{}", item.ident));
                        aliases.push((module, item));
                    }
                    Item::Struct(item) => {
                        names
                            .declared_types
                            .insert(format!("{module}::{}", item.ident));
                    }
                    Item::Enum(item) => {
                        names
                            .declared_types
                            .insert(format!("{module}::{}", item.ident));
                    }
                    _ => {}
                }
            }
        }
        // Bind locally imported module names before following aliases (use wire::Value).
        let bindings: BTreeSet<_> = names.imports.keys().cloned().collect();
        for (binding, target) in &mut names.imports {
            let module = binding.rsplit_once("::").unwrap().0;
            let first = target.split("::").next().unwrap();
            let local = format!("{module}::{first}");
            if first != "storage"
                && local != *binding
                && (bindings.contains(&local) || modules.contains_key(&local))
            {
                *target = format!("{module}::{target}");
            }
        }
        loop {
            let before = names.json_types.len();
            for (module, alias) in &aliases {
                let mut check = JsonType::new(&names, module);
                check.visit_type(&alias.ty);
                if check.found {
                    names
                        .json_types
                        .insert(format!("{module}::{}", alias.ident));
                }
            }
            if before == names.json_types.len() {
                return names;
            }
        }
    }
}

struct JsonType<'a> {
    names: &'a Names,
    module: &'a str,
    found: bool,
    type_parameters: BTreeSet<String>,
}

impl<'a> JsonType<'a> {
    fn new(names: &'a Names, module: &'a str) -> Self {
        Self {
            names,
            module,
            found: false,
            type_parameters: BTreeSet::new(),
        }
    }
}

impl<'ast> Visit<'ast> for JsonType<'_> {
    fn visit_signature(&mut self, signature: &'ast syn::Signature) {
        self.type_parameters.extend(
            signature
                .generics
                .type_params()
                .map(|param| param.ident.to_string()),
        );
        visit::visit_signature(self, signature);
    }
    fn visit_path(&mut self, path: &'ast syn::Path) {
        let text = path
            .segments
            .iter()
            .map(|part| part.ident.unraw().to_string())
            .collect::<Vec<_>>()
            .join("::");
        let full = import_path(self.module, &text);
        if path.leading_colon.is_some()
            || !self
                .type_parameters
                .contains(text.split("::").next().unwrap())
        {
            self.found |= self.names.is_json(&full, &mut BTreeSet::new())
                || (path.leading_colon.is_none()
                    && self
                        .names
                        .is_json(&format!("{}::{text}", self.module), &mut BTreeSet::new()));
        }
        visit::visit_path(self, path);
    }
}

fn outside_storage(vis: &Visibility, module: &str) -> bool {
    match vis {
        Visibility::Public(_) => true,
        Visibility::Restricted(vis) => {
            let path = vis
                .path
                .segments
                .iter()
                .map(|part| part.ident.to_string())
                .collect::<Vec<_>>()
                .join("::");
            import_path(module, &path).is_empty()
        }
        Visibility::Inherited => false,
    }
}

pub(super) fn storage_json_api(modules: &Modules) -> BTreeSet<String> {
    let names = Names::collect(modules);
    let mut exposed: BTreeSet<_> = names
        .exported_imports
        .iter()
        .filter(|path| names.is_json(path, &mut BTreeSet::new()))
        .cloned()
        .collect();
    for (module, items) in modules {
        for item in items {
            let mut check = JsonType::new(&names, module);
            match item {
                Item::Fn(item) if outside_storage(&item.vis, module) => {
                    check.visit_signature(&item.sig);
                    if check.found {
                        exposed.insert(format!("{module}::{}", item.sig.ident));
                    }
                }
                Item::Impl(item) => {
                    let Type::Path(owner) = &*item.self_ty else {
                        continue;
                    };
                    let owner = &owner.path.segments.last().unwrap().ident;
                    if items.iter().any(|item| matches!(item, Item::Struct(ty) if ty.ident == *owner && !outside_storage(&ty.vis,module))) {
                        continue;
                    }
                    for member in &item.items {
                        if let syn::ImplItem::Type(assoc) = member {
                            // A public trait can expose Value through e.g. Deref::Target.
                            if item.trait_.is_some() {
                                let mut check = JsonType::new(&names, module);
                                check.visit_type(&assoc.ty);
                                if check.found {
                                    exposed.insert(format!("{module}::{owner}::{}", assoc.ident));
                                }
                            }
                        }
                        if let syn::ImplItem::Fn(method) = member {
                            if !test_attrs(&method.attrs) && outside_storage(&method.vis, module) {
                                let mut check = JsonType::new(&names, module);
                                check.visit_signature(&method.sig);
                                if check.found {
                                    exposed
                                        .insert(format!("{module}::{owner}::{}", method.sig.ident));
                                }
                            }
                        }
                    }
                }
                Item::Struct(item) if outside_storage(&item.vis, module) => {
                    for (index, field) in item.fields.iter().enumerate() {
                        if outside_storage(&field.vis, module) {
                            let mut check = JsonType::new(&names, module);
                            check.visit_type(&field.ty);
                            if check.found {
                                let name = field
                                    .ident
                                    .as_ref()
                                    .map_or_else(|| index.to_string(), ToString::to_string);
                                exposed.insert(format!("{module}::{}::{name}", item.ident));
                            }
                        }
                    }
                }
                Item::Type(item) if outside_storage(&item.vis, module) => {
                    check.visit_type(&item.ty);
                    if check.found {
                        exposed.insert(format!("{module}::{}", item.ident));
                    }
                }
                Item::Enum(item) if outside_storage(&item.vis, module) => {
                    for variant in &item.variants {
                        let mut check = JsonType::new(&names, module);
                        check.visit_fields(&variant.fields);
                        if check.found {
                            exposed.insert(format!("{module}::{}::{}", item.ident, variant.ident));
                        }
                    }
                }
                Item::Trait(item) if outside_storage(&item.vis, module) => {
                    for member in &item.items {
                        if let syn::TraitItem::Fn(method) = member {
                            let mut check = JsonType::new(&names, module);
                            check.visit_signature(&method.sig);
                            if check.found {
                                exposed.insert(format!(
                                    "{module}::{}::{}",
                                    item.ident, method.sig.ident
                                ));
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
    exposed
}
