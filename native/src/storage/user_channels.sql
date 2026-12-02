CREATE TEMP VIEW user_bot_profiles AS
SELECT id, CASE WHEN json_extract(data, '$.bot.pendingPrompt') IS NOT NULL
                 AND json_extract(data, '$.awaitingUserResponse') IS NULL
                THEN json_set(data, '$.bot.pendingPrompt', NULL)
                ELSE data END AS data
FROM bots;

CREATE TEMP VIEW workspace_channels AS
SELECT channel.id,
       CASE WHEN channel.data->>'$.kind' = 'direct' THEN
            json_set(channel.data, '$.name',
                CASE WHEN channel.data->>'$.archived' = 1 AND channel.data->>'$.name' IS NOT NULL
                     THEN channel.data->>'$.name'
                     ELSE (SELECT group_concat(coalesce(bot.data->>'$.name', member.value), ' ↔ ' ORDER BY member.key)
                           FROM json_each(channel.data, '$.memberIds') AS member
                           LEFT JOIN bots AS bot ON bot.id = member.value AND channel.data->>'$.archived' IS NOT 1)
                END)
            ELSE channel.data
       END AS data
FROM chats AS channel;

CREATE TEMP VIEW user_channels AS
SELECT id, data FROM workspace_channels
WHERE data->>'$.kind' IS NOT 'direct' OR data->>'$.includesUser' = 1;
