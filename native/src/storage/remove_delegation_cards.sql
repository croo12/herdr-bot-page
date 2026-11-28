-- A tracker posted to its own destination was also the delivered message.
-- Keep those messages, unfinished requests, and entries carrying independent tasks.
CREATE TEMP TABLE obsolete_cards (
    chat TEXT, seq INTEGER, id TEXT, parent TEXT, PRIMARY KEY(chat,id)
);
INSERT INTO obsolete_cards
SELECT chat, seq, data->>'$.id', data->>'$.replyTo' FROM entries
WHERE data->>'$.kind' = 'send-message'
  AND data->>'$.delegation.state' IN ('completed','failed','interrupted')
  AND data->>'$.delegation.targetChatId' != chat
  AND 'history:' || (data->>'$.delegation.targetChatId') != chat
  AND json_type(data,'$.task') IS NOT 'object'
  AND NOT EXISTS (SELECT 1 FROM inbox WHERE inbox.chat=entries.chat AND inbox.seq=entries.seq);

-- Follow nested trackers back to the nearest surviving message in the same thread.
WITH RECURSIVE ancestors(chat,id,seq,parent) AS (
    SELECT chat,id,seq,parent FROM obsolete_cards
    UNION ALL
    SELECT a.chat,a.id,c.seq,c.parent FROM ancestors a
    JOIN obsolete_cards c ON c.chat=a.chat AND c.id=a.parent AND c.seq<a.seq
), roots AS MATERIALIZED (
    SELECT a.chat,a.id,a.parent FROM ancestors a
    WHERE NOT EXISTS (SELECT 1 FROM obsolete_cards c WHERE c.chat=a.chat AND c.id=a.parent)
)
UPDATE obsolete_cards AS c SET parent=(SELECT r.parent FROM roots r WHERE r.chat=c.chat AND r.id=c.id);

UPDATE entries AS e SET data=CASE WHEN c.parent IS NULL THEN json_remove(e.data,'$.replyTo')
    ELSE json_set(e.data,'$.replyTo',c.parent) END
FROM obsolete_cards c WHERE e.chat=c.chat AND e.data->>'$.replyTo'=c.id;
UPDATE message_origins AS o SET origin_message=c.parent
FROM obsolete_cards c WHERE o.origin_chat=c.chat AND o.origin_message=c.id;
DELETE FROM message_origins WHERE (chat,message) IN (SELECT chat,id FROM obsolete_cards);
DELETE FROM entries WHERE (chat,seq) IN (SELECT chat,seq FROM obsolete_cards);

UPDATE entries SET data=json_remove(data,'$.delegation','$.delegatedFrom','$.delegationId')
WHERE json_type(data,'$.delegation') IS NOT NULL OR json_type(data,'$.delegatedFrom') IS NOT NULL
   OR json_type(data,'$.delegationId') IS NOT NULL;
DROP INDEX IF EXISTS delegation_prompts;

-- Rebuild sidebar previews and unread positions for conversations that lost a card.
WITH summaries AS (
    SELECT c.id, (SELECT e.data FROM entries e WHERE e.chat=c.id ORDER BY seq DESC LIMIT 1) AS latest,
        coalesce(max(e.seq) FILTER (WHERE e.data->>'$.kind' != 'message'),0) AS incoming,
        count(e.seq) FILTER (WHERE e.data->>'$.kind' != 'message'
            AND e.seq>coalesce(c.data->>'$.lastReadSeq',0)) AS unread
    FROM chats c LEFT JOIN entries e ON e.chat=c.id
    WHERE c.id IN (SELECT chat FROM obsolete_cards) GROUP BY c.id
)
UPDATE chats AS c SET data=json_set(c.data,
    '$.lastMessageId',s.latest->>'$.id',
    '$.lastMessageAt',coalesce(s.latest->>'$.timestampMs',0),
    '$.lastActivityAt',coalesce(s.latest->>'$.timestampMs',c.data->>'$.createdAt'),
    '$.lastMessagePreview',CASE WHEN s.latest IS NOT NULL THEN
        substr(coalesce(s.latest->>'$.content',s.latest->>'$.message.content',s.latest->>'$.prompt.question',''),1,180) END,
    '$.lastIncomingSeq',s.incoming,
    '$.lastReadSeq',min(coalesce(c.data->>'$.lastReadSeq',0),coalesce(s.latest->>'$.seq',0)),
    '$.unreadCount',s.unread,'$.hasUnread',json(CASE WHEN s.unread>0 THEN 'true' ELSE 'false' END))
FROM summaries s WHERE s.id=c.id;
DROP TABLE obsolete_cards;
PRAGMA user_version=3;
