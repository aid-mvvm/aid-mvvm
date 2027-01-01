use sample_client_core::api_example;

#[test]
fn serializes_and_deserializes_generated_dtos() -> Result<(), Box<dyn std::error::Error>> {
    let body = api_example::serialize_create_request("Example", false)?;
    assert!(body.contains("\"title\":\"Example\""));
    let response = r#"{"items":[{"id":"1","title":"Example","completed":false}],"total":1}"#;
    let parsed = api_example::deserialize_list_response(response)?;
    assert_eq!(parsed.items.len(), 1);
    assert_eq!(parsed.total, 1);
    let item =
        api_example::deserialize_catalog_item(r#"{"id":"1","title":"Example","completed":false}"#)?;
    assert_eq!(item.id, "1");
    Ok(())
}
