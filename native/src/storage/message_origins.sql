-- Private context for the sender of a question. Other participants only see the message.
CREATE TABLE message_origins(
    chat TEXT NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
    message TEXT NOT NULL,
    sender TEXT NOT NULL REFERENCES bots(id) ON DELETE CASCADE,
    origin_chat TEXT NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
    origin_message TEXT,
    PRIMARY KEY(chat, message)
);

INSERT INTO message_origins(chat, message, sender, origin_chat, origin_message)
SELECT question.chat, json_extract(question.data,'$.id'), sender.id, origin.id,
       json_extract(question.data,'$.delegatedFrom.rootId')
FROM entries AS question
JOIN bots AS sender ON sender.id=json_extract(question.data,'$.author.id')
JOIN chats AS origin ON origin.id=json_extract(question.data,'$.delegatedFrom.chatId')
WHERE json_type(question.data,'$.delegatedFrom')='object';
PRAGMA user_version=2;
