json(CASE
    WHEN json_valid(m.request_json)
      AND json_valid(r.result_json)
      AND (r.usage_json IS NULL OR json_valid(r.usage_json))
    THEN json_object(
        'message', json_object('request_sha256', m.request_sha256, 'request_json', json(m.request_json)),
        'response', json_object('insert_seq', r.insert_seq, 'row', json_object(
            'session_id', r.session_id,
            'request_sha256', r.request_sha256,
            'model_requested', r.model_requested,
            'model_answered', r.model_answered,
            'provider', r.provider,
            'repo', r.repo,
            'project', r.project,
            'agent_role', r.agent_role,
            'tool', r.tool,
            'tool_version', r.tool_version,
            'usage_json', json(r.usage_json),
            'result_json', json(r.result_json)
        ))
    )
END)
