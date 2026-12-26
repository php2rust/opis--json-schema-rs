//! Upstream: opis/json-schema tests/HelperTest.php
#![expect(
    non_snake_case,
    reason = "test names follow the upstream PHPUnit methods"
)]

use php2rs_compatibility_tools::value::array::PhpArray;
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::value::Value;
use php2rs_opis_json_schema::helper;

fn assoc(entries: Vec<(&str, Value)>) -> Value {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(key, value);
    }
    Value::Array(array)
}

fn prop(value: &Value, name: &str) -> Value {
    match value {
        Value::Object(o) => o
            .properties()
            .get(&name.into())
            .cloned()
            .unwrap_or_default(),
        _ => panic!("not an object: {value:?}"),
    }
}

fn index(value: &Value, i: i64) -> Value {
    match value {
        Value::Array(a) => a.get(&i.into()).cloned().unwrap_or_default(),
        _ => panic!("not an array: {value:?}"),
    }
}

fn assert_same_str(expected: &str, actual: &Value) {
    assert!(actual.identical(&Value::from(expected)), "{actual:?}");
}

#[test]
fn testConvertAssocArrayToObject() {
    let object = helper::convert_assoc_array_to_object(&assoc(vec![(
        "a",
        assoc(vec![("b", assoc(vec![("c", Value::from("d"))]))]),
    )]));
    assert_same_str("d", &prop(&prop(&prop(&object, "a"), "b"), "c"));
}

#[test]
fn testConvertAssocArrayWithObjectToObject() {
    let inner = {
        let mut array = PhpArray::new();
        array.insert("b", assoc(vec![("c", Value::from("d"))]));
        StdClass::object(array)
    };
    let object = helper::convert_assoc_array_to_object(&assoc(vec![("a", inner)]));
    assert_same_str("d", &prop(&prop(&prop(&object, "a"), "b"), "c"));
}

#[test]
fn testConvertAssocArrayWithIndexedArrayToObject() {
    let list = Value::Array(PhpArray::list([
        Value::from("b"),
        assoc(vec![("c", Value::from("d"))]),
    ]));
    let object = helper::convert_assoc_array_to_object(&assoc(vec![("a", list)]));
    assert_same_str("b", &index(&prop(&object, "a"), 0));
    assert_same_str("d", &prop(&index(&prop(&object, "a"), 1), "c"));
}

#[test]
fn testConvertAssocArrayToObjectWithScalar() {
    assert!(matches!(
        helper::convert_assoc_array_to_object(&Value::Null),
        Value::Null
    ));
    assert!(helper::convert_assoc_array_to_object(&Value::Int(2)).identical(&Value::Int(2)));
    assert_same_str(
        "foo",
        &helper::convert_assoc_array_to_object(&Value::from("foo")),
    );
    assert!(
        helper::convert_assoc_array_to_object(&Value::Bool(true)).identical(&Value::Bool(true))
    );
}
