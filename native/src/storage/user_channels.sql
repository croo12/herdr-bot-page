CREATE TEMP VIEW user_bot_profiles AS
SELECT id, CASE WHEN json_extract(data, '$.bot.status') = 'blocked'
                 AND json_extract(data, '$.awaitingUserResponse') IS NULL
                THEN json_set(data, '$.bot.pendingPrompt', NULL)
                ELSE data END AS data
FROM bots;

CREATE TEMP VIEW user_channels AS
SELECT channel.id,
       CASE WHEN peer.id IS NULL THEN channel.data
            ELSE json_set(channel.data, '$.name', json_extract(peer.data, '$.name'))
       END AS data
FROM chats AS channel
LEFT JOIN bots AS peer
  ON json_extract(channel.data, '$.kind') = 'direct'
 AND json_extract(channel.data, '$.archived') IS NOT 1
 AND peer.id = json_extract(channel.data, '$.memberIds[0]')
WHERE json_extract(channel.data, '$.kind') IS NOT 'direct'
   OR json_extract(channel.data, '$.includesUser') = 1;
