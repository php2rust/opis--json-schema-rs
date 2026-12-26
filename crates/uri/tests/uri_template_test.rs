//! Upstream: opis/uri tests/UriTemplateTest.php
#![expect(
    non_snake_case,
    reason = "test names follow the upstream PHPUnit methods"
)]

use php2rs_compatibility_tools::value::array::PhpArray;
use php2rs_compatibility_tools::value::json::decode_assoc;
use php2rs_compatibility_tools::value::value::Value;
use php2rs_opis_uri::UriTemplate;
use rstest::rstest;

/// `json_decode($json, true)`: the variables as a PHP array.
#[expect(clippy::unwrap_used, reason = "the test JSON is valid")]
fn vars(json: &str) -> PhpArray {
    match decode_assoc(json.as_bytes(), 512, false).unwrap() {
        Value::Array(array) => array,
        _ => PhpArray::new(),
    }
}

// rfc6570DataProvider(): https://tools.ietf.org/html/rfc6570#section-1.2
const VARS_1: &str = r#"{"var":"value","hello":"Hello World!"}"#;
const VARS_2: &str = r#"{"var":"value","hello":"Hello World!","path":"/foo/bar"}"#;
const VARS_3: &str =
    r#"{"var":"value","hello":"Hello World!","path":"/foo/bar","empty":"","x":1024,"y":768}"#;
const VARS_4: &str = r#"{"var":"value","hello":"Hello World!","path":"/foo/bar","list":["red","green","blue"],"keys":{"semi":";","dot":".","comma":","}}"#;

// rfc6570DataProvider() and resolveDataProvider()
#[rstest]
#[case("{var}", "value", VARS_1)]
#[case("{hello}", "Hello%20World%21", VARS_1)]
#[case("{+var}", "value", VARS_2)]
#[case("{+hello}", "Hello%20World!", VARS_2)]
#[case("{+path}/here", "/foo/bar/here", VARS_2)]
#[case("here?ref={+path}", "here?ref=/foo/bar", VARS_2)]
#[case("X{#var}", "X#value", VARS_2)]
#[case("X{#hello}", "X#Hello%20World!", VARS_2)]
#[case("{+x,hello,y}", "1024,Hello%20World!,768", VARS_3)]
#[case("{+path,x}/here", "/foo/bar,1024/here", VARS_3)]
#[case("{#x,hello,y}", "#1024,Hello%20World!,768", VARS_3)]
#[case("{#path,x}/here", "#/foo/bar,1024/here", VARS_3)]
#[case("X{.var}", "X.value", VARS_3)]
#[case("X{.x,y}", "X.1024.768", VARS_3)]
#[case("{/var}", "/value", VARS_3)]
#[case("{/var,x}/here", "/value/1024/here", VARS_3)]
#[case("{;x,y}", ";x=1024;y=768", VARS_3)]
#[case("{;x,y,empty}", ";x=1024;y=768;empty", VARS_3)]
#[case("{?x,y}", "?x=1024&y=768", VARS_3)]
#[case("{?x,y,empty}", "?x=1024&y=768&empty=", VARS_3)]
#[case("?fixed=yes{&x}", "?fixed=yes&x=1024", VARS_3)]
#[case("{&x,y,empty}", "&x=1024&y=768&empty=", VARS_3)]
#[case("{var:3}", "val", VARS_4)]
#[case("{var:30}", "value", VARS_4)]
#[case("{list}", "red,green,blue", VARS_4)]
#[case("{list*}", "red,green,blue", VARS_4)]
#[case("{keys}", "semi,%3B,dot,.,comma,%2C", VARS_4)]
#[case("{keys*}", "semi=%3B,dot=.,comma=%2C", VARS_4)]
#[case("{+path:6}/here", "/foo/b/here", VARS_4)]
#[case("{+list}", "red,green,blue", VARS_4)]
#[case("{+list*}", "red,green,blue", VARS_4)]
#[case("{+keys}", "semi,;,dot,.,comma,,", VARS_4)]
#[case("{+keys*}", "semi=;,dot=.,comma=,", VARS_4)]
#[case("{#path:6}/here", "#/foo/b/here", VARS_4)]
#[case("{#list}", "#red,green,blue", VARS_4)]
#[case("{#list*}", "#red,green,blue", VARS_4)]
#[case("{#keys}", "#semi,;,dot,.,comma,,", VARS_4)]
#[case("{#keys*}", "#semi=;,dot=.,comma=,", VARS_4)]
#[case("X{.var:3}", "X.val", VARS_4)]
#[case("X{.list}", "X.red,green,blue", VARS_4)]
#[case("X{.list*}", "X.red.green.blue", VARS_4)]
#[case("X{.keys}", "X.semi,%3B,dot,.,comma,%2C", VARS_4)]
#[case("X{.keys*}", "X.semi=%3B.dot=..comma=%2C", VARS_4)]
#[case("{/var:1,var}", "/v/value", VARS_4)]
#[case("{/list}", "/red,green,blue", VARS_4)]
#[case("{/list*}", "/red/green/blue", VARS_4)]
#[case("{/list*,path:4}", "/red/green/blue/%2Ffoo", VARS_4)]
#[case("{/keys}", "/semi,%3B,dot,.,comma,%2C", VARS_4)]
#[case("{/keys*}", "/semi=%3B/dot=./comma=%2C", VARS_4)]
#[case("{;hello:5}", ";hello=Hello", VARS_4)]
#[case("{;list}", ";list=red,green,blue", VARS_4)]
#[case("{;list*}", ";list=red;list=green;list=blue", VARS_4)]
#[case("{;keys}", ";keys=semi,%3B,dot,.,comma,%2C", VARS_4)]
#[case("{;keys*}", ";semi=%3B;dot=.;comma=%2C", VARS_4)]
#[case("{?var:3}", "?var=val", VARS_4)]
#[case("{?list}", "?list=red,green,blue", VARS_4)]
#[case("{?list*}", "?list=red&list=green&list=blue", VARS_4)]
#[case("{?keys}", "?keys=semi,%3B,dot,.,comma,%2C", VARS_4)]
#[case("{?keys*}", "?semi=%3B&dot=.&comma=%2C", VARS_4)]
#[case("{&var:3}", "&var=val", VARS_4)]
#[case("{&list}", "&list=red,green,blue", VARS_4)]
#[case("{&list*}", "&list=red&list=green&list=blue", VARS_4)]
#[case("{&keys}", "&keys=semi,%3B,dot,.,comma,%2C", VARS_4)]
#[case("{&keys*}", "&semi=%3B&dot=.&comma=%2C", VARS_4)]
#[case(
    "http://www.example.com/foo{?query,number}",
    "http://www.example.com/foo?query=mycelium&number=100",
    r#"{"query":"mycelium","number":100}"#
)]
#[case(
    "http://www.example.com/foo{?query,number}",
    "http://www.example.com/foo?number=100",
    r#"{"number":100}"#
)]
#[case("{/a,b*}{?a:1,b*}", "/ABC/1/2?a=A&b=1&b=2", r#"{"a":"ABC","b":[1,2]}"#)]
fn testResolve(#[case] template: &str, #[case] result: &str, #[case] json: &str) {
    assert_eq!(
        UriTemplate::new(template).resolve(&vars(json)).unwrap(),
        result
    );
}

/// One case of `jsonDataProvider()`: <https://github.com/uri-templates/uritemplate-test>
fn check_json_case(
    variables: &PhpArray,
    template: &str,
    expected: &serde_json::Value,
) -> Result<(), String> {
    let resolved = || {
        UriTemplate::new(template)
            .resolve(variables)
            .map_err(|e| e.message())
    };
    match expected {
        serde_json::Value::Bool(false) => {
            if !UriTemplate::is_template(template) {
                return Ok(());
            }
            let result = resolved()?;
            if result.is_empty() {
                Ok(())
            } else {
                Err(format!("{template}: {result:?} is not empty"))
            }
        }
        serde_json::Value::Array(options) => {
            let result = resolved()?;
            if options
                .iter()
                .any(|option| option.as_str() == Some(result.as_str()))
            {
                Ok(())
            } else {
                Err(format!("{template}: {result:?} is not one of {expected}"))
            }
        }
        _ => {
            let result = resolved()?;
            if expected.as_str() == Some(result.as_str()) {
                Ok(())
            } else {
                Err(format!("{template}: {result:?} != {expected}"))
            }
        }
    }
}

#[rstest]
#[case::spec_examples(include_str!("data/uri-template/spec-examples.json"))]
#[case::spec_examples_by_section(include_str!("data/uri-template/spec-examples-by-section.json"))]
#[case::extended_tests(include_str!("data/uri-template/extended-tests.json"))]
#[case::negative_tests(include_str!("data/uri-template/negative-tests.json"))]
fn testJSON(#[case] file: &str) {
    let json: serde_json::Map<String, serde_json::Value> = serde_json::from_str(file).unwrap();
    let decoded = decode_assoc(file.as_bytes(), 512, false).unwrap();
    let Value::Array(categories) = decoded else {
        panic!("not an object")
    };
    let mut failures = Vec::new();
    for (category, data) in &json {
        let Some(Value::Array(category_data)) = categories.get(&category.as_str().into()) else {
            continue;
        };
        let Some(Value::Array(variables)) = category_data.get(&"variables".into()) else {
            continue;
        };
        for test in data["testcases"].as_array().unwrap() {
            let template = test[0].as_str().unwrap();
            if let Err(failure) = check_json_case(variables, template, &test[1]) {
                failures.push(format!("{category}: {failure}"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
