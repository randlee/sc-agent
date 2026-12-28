use sc_agent_schema::*;

const RESPONSE_COLUMNS: [&str; 12] = [
    "session_id",
    "request_sha256",
    "model_requested",
    "model_answered",
    "provider",
    "repo",
    "project",
    "agent_role",
    "tool",
    "tool_version",
    "usage_json",
    "result_json",
];

#[test]
fn insert_response_names_every_column() {
    for column in RESPONSE_COLUMNS {
        assert!(INSERT_RESPONSE_SQL.contains(column), "missing {column}");
    }
    assert_eq!(INSERT_RESPONSE_SQL.matches('?').count(), 12);
}

#[test]
fn create_list_is_complete() {
    assert_eq!(CORE_CREATE_SQL.len(), 8);
    let tables = [
        SCHEMA_VERSIONS_TABLE_SQL,
        MESSAGES_TABLE_SQL,
        RESPONSES_TABLE_SQL,
        RUNS_TABLE_SQL,
        RUN_ENDS_TABLE_SQL,
        RUN_ENTRIES_TABLE_SQL,
    ];
    for (i, sql) in tables.iter().enumerate() {
        assert_eq!(CORE_CREATE_SQL[i], *sql);
        assert!(sql.starts_with("CREATE TABLE"));
    }
    assert_eq!(CORE_CREATE_SQL[6], RESPONSES_CACHE_INDEX_SQL);
    assert_eq!(CORE_CREATE_SQL[7], RUN_ENTRIES_SESSION_INDEX_SQL);
}

#[test]
fn result_insert_and_create_match_the_shared_schema() {
    let columns = INSERT_RESULT_SQL
        .split_once('(')
        .unwrap()
        .1
        .split_once(')')
        .unwrap()
        .0;
    assert_eq!(
        columns.split(',').map(str::trim).collect::<Vec<_>>(),
        RESULT_COLUMNS
    );
    assert_eq!(INSERT_RESULT_SQL.matches('?').count(), RESULT_COLUMNS.len());
    assert_eq!(
        RESULTS_CREATE_SQL,
        [
            RESULT_RUNS_TABLE_SQL,
            RESULTS_TABLE_SQL,
            RESULT_SESSIONS_TABLE_SQL
        ]
    );
    assert!(
        RESULTS_CREATE_SQL
            .iter()
            .all(|sql| sql.starts_with("CREATE TABLE") && sql.ends_with("STRICT"))
    );
}
