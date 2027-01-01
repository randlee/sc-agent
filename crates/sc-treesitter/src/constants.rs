use tree_sitter_language::LanguageFn;

/// Grammar name, file extensions and parser.
pub const LANGUAGES: &[(&str, &[&str], LanguageFn)] = &[
    ("c", &["c", "h"], tree_sitter_c::LANGUAGE),
    ("csharp", &["cs"], tree_sitter_c_sharp::LANGUAGE),
    ("go", &["go"], tree_sitter_go::LANGUAGE),
    ("python", &["py", "pyi"], tree_sitter_python::LANGUAGE),
    ("rust", &["rs"], tree_sitter_rust::LANGUAGE),
];

/// Language, query name, description and query text.
pub const PREDEFINED: &[(&str, &str, &str, &str)] = &[
    (
        "c",
        "enums",
        "Enums with a name and a body, with the comments before it, even across blank lines, and a comment that ends the line before; does not see enums without a tag or typedef; an enum with a tag and a typedef is listed under each name, with the comments only under the typedef name; a macro the parser does not know can hide a definition or its comments.",
        r#"((comment)* @item . (type_definition type: (enum_specifier body: (_)) declarator: (_) @name) @item)
((comment)* @item . (enum_specifier name: (_) @name body: (_)) @item)"#,
    ),
    (
        "c",
        "function-declarations",
        "Function declarations with their name, with the comments before it, even across blank lines, and a comment that ends the line before; does not see functions with a body, function pointers, functions that return a function pointer or three or more pointers; a declaration with multiple names is listed once per name; a macro the parser does not know can hide a declaration or cut off the start of its text, as in MYLIB_API struct foo *f(void).",
        r#"((comment)* @item . (declaration declarator: [
(function_declarator declarator: (identifier) @name)
(pointer_declarator declarator: (function_declarator declarator: (identifier) @name))
(pointer_declarator declarator: (pointer_declarator declarator: (function_declarator declarator: (identifier) @name)))
]) @item)"#,
    ),
    (
        "c",
        "struct-fields",
        "Struct fields with owner, name and type; the name keeps * and [n], and const is seen only in the match text; does not see fields inside #if or #ifdef or in a nested struct or union without a tag, which the structs query shows, or the fields of unions.",
        r#"(type_definition type: (struct_specifier body: (field_declaration_list (field_declaration type: (_) @type declarator: (_) @name) @item)) declarator: (_) @owner)
(struct_specifier name: (_) @owner body: (field_declaration_list (field_declaration type: (_) @type declarator: (_) @name) @item))"#,
    ),
    (
        "c",
        "structs",
        "Structs with a name and a body, with the comments before it, even across blank lines, and a comment that ends the line before; does not see unions, or structs without a tag or typedef; a struct with a tag and a typedef is listed under each name, with the comments only under the typedef name; a macro the parser does not know can hide a definition or its comments.",
        r#"((comment)* @item . (type_definition type: (struct_specifier body: (_)) declarator: (_) @name) @item)
((comment)* @item . (struct_specifier name: (_) @name body: (_)) @item)"#,
    ),
    (
        "c",
        "variants",
        "Enum values with owner, name and value; does not see values inside #if or #ifdef, which the enums query shows, or values of enums without a tag or typedef.",
        r#"(type_definition type: (enum_specifier body: (enumerator_list (enumerator name: (_) @name value: (_)? @value) @item)) declarator: (_) @owner)
(enum_specifier name: (_) @owner body: (enumerator_list (enumerator name: (_) @name value: (_)? @value) @item))"#,
    ),
    (
        "csharp",
        "classes",
        "Classes with their name and attributes, with the comments before it, even across blank lines, and a comment that ends the line before; nested classes are listed too; a partial class is listed once per part; records are not included; does not see types that a source generator makes.",
        r#"([(comment) (documentation_comment)]* @item . (class_declaration name: (_) @name) @item)"#,
    ),
    (
        "csharp",
        "enums",
        "Enums with their name and attributes, with the comments before it, even across blank lines, and a comment that ends the line before; does not see types that a source generator makes.",
        r#"([(comment) (documentation_comment)]* @item . (enum_declaration name: (_) @name) @item)"#,
    ),
    (
        "csharp",
        "interfaces",
        "Interfaces with their name and attributes, with the comments before it, even across blank lines, and a comment that ends the line before; a partial interface is listed once per part; does not see types that a source generator makes.",
        r#"([(comment) (documentation_comment)]* @item . (interface_declaration name: (_) @name) @item)"#,
    ),
    (
        "csharp",
        "records",
        "Records with their name and attributes, with the comments before it, even across blank lines, and a comment that ends the line before; covers record, record class and record struct; the structs query also lists record structs; does not see types that a source generator makes.",
        r#"([(comment) (documentation_comment)]* @item . (record_declaration name: (_) @name) @item)"#,
    ),
    (
        "csharp",
        "struct-fields",
        "Fields, properties and record parameters of structs and record structs, with owner, name and type; does not see events, indexers, or types that a source generator makes.",
        r#"(struct_declaration name: (_) @owner body: (declaration_list (field_declaration (variable_declaration type: (_) @type (variable_declarator name: (_) @name))) @item))
(struct_declaration name: (_) @owner body: (declaration_list (property_declaration type: (_) @type name: (_) @name) @item))
(record_declaration "struct" name: (_) @owner body: (declaration_list (field_declaration (variable_declaration type: (_) @type (variable_declarator name: (_) @name))) @item))
(record_declaration "struct" name: (_) @owner (parameter_list (parameter type: (_) @type name: (_) @name) @item))
(record_declaration "struct" name: (_) @owner body: (declaration_list (property_declaration type: (_) @type name: (_) @name) @item))"#,
    ),
    (
        "csharp",
        "structs",
        "Structs and record structs with their name and attributes, with the comments before it, even across blank lines, and a comment that ends the line before; a partial struct is listed once per part; does not see types that a source generator makes.",
        r#"([(comment) (documentation_comment)]* @item . (struct_declaration name: (_) @name) @item)
([(comment) (documentation_comment)]* @item . (record_declaration "struct" name: (_) @name) @item)"#,
    ),
    (
        "csharp",
        "variants",
        "Enum values with owner, name and value; does not see types that a source generator makes.",
        r#"(enum_declaration name: (_) @owner body: (enum_member_declaration_list (enum_member_declaration name: (_) @name value: (_)? @value) @item))"#,
    ),
    (
        "python",
        "branches",
        "Patterns of match-statement cases; does not see guards or case bodies.",
        "(case_clause (case_pattern) @arm)",
    ),
    (
        "python",
        "class-fields",
        "Class-body assignments with owner, name, annotation and value; does not see fields set in methods, inside a statement such as if, or by tuple assignment.",
        "(class_definition name: (identifier) @owner body: (block (expression_statement (assignment left: (identifier) @name type: (type)? @type right: (_)? @value)) @item))",
    ),
    (
        "python",
        "classes",
        "Classes with their name, bases and decorators; does not see comments above the class.",
        r#"(module (class_definition name: (identifier) @name superclasses: (argument_list)? @bases) @item)
(block (class_definition name: (identifier) @name superclasses: (argument_list)? @bases) @item)
(decorated_definition definition: (class_definition name: (identifier) @name superclasses: (argument_list)? @bases)) @item"#,
    ),
    (
        "python",
        "functions",
        "Functions and methods with their name and decorators; does not see comments above the function.",
        r"(module (function_definition name: (identifier) @name) @item)
(block (function_definition name: (identifier) @name) @item)
(decorated_definition definition: (function_definition name: (identifier) @name)) @item",
    ),
    (
        "rust",
        "attributes",
        "Attributes of structs, enums, fields and variants, with owner and member name; does not see items made inside macro_rules! or other macro calls.",
        r"((attribute_item) @item . [(attribute_item) (line_comment)]* . [(struct_item name: (_) @owner) (enum_item name: (_) @owner)])
(struct_item name: (_) @owner body: (field_declaration_list (attribute_item) @item . [(attribute_item) (line_comment)]* . (field_declaration name: (_) @name)))
(enum_item name: (_) @owner body: (enum_variant_list (attribute_item) @item . [(attribute_item) (line_comment)]* . (enum_variant name: (_) @name)))",
    ),
    (
        "rust",
        "enums",
        "Enums with their name, whole definition and attributes, with the comments before it, even across blank lines, and a comment that ends the line before; does not see items made inside macro_rules! or other macro calls.",
        r#"([(attribute_item) (line_comment) (block_comment)]* @item . (enum_item name: (type_identifier) @name) @item)"#,
    ),
    (
        "rust",
        "functions",
        "Functions and methods with a body, with their name and attributes, with the comments before it, even across blank lines, and a comment that ends the line before; does not see items made inside macro_rules! or other macro calls.",
        "([(attribute_item) (line_comment) (block_comment)]* @item . (function_item name: (identifier) @name) @item)",
    ),
    (
        "rust",
        "impls",
        "Impl blocks with their type and trait; does not see items made inside macro_rules! or other macro calls.",
        "(impl_item trait: (_)? @trait type: (_) @type) @item",
    ),
    (
        "rust",
        "match-arms",
        "Match arm patterns; does not see arm bodies.",
        "(match_arm pattern: (_) @arm)",
    ),
    (
        "rust",
        "struct-fields",
        "Named struct fields with owner, name and type; the attributes query lists their attributes; does not see tuple fields, fields of enum variants, fields of unions, or items made inside macro_rules! or other macro calls.",
        "(struct_item name: (_) @owner body: (field_declaration_list (field_declaration name: (_) @name type: (_) @type) @item))",
    ),
    (
        "rust",
        "structs",
        "Structs with their name, whole definition and attributes, with the comments before it, even across blank lines, and a comment that ends the line before; does not see items made inside macro_rules! or other macro calls.",
        r#"([(attribute_item) (line_comment) (block_comment)]* @item . (struct_item name: (type_identifier) @name) @item)"#,
    ),
    (
        "rust",
        "variants",
        "Enum variants with owner, name and value; the attributes query lists their attributes; does not see items made inside macro_rules! or other macro calls.",
        "(enum_item name: (_) @owner body: (enum_variant_list (enum_variant name: (_) @name value: (_)? @value) @item))",
    ),
];
