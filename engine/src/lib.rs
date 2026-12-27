//! Native Canvas documents without terminal state or automatic layout.
pub mod data;
use data::CanvasData;

pub fn decode(source: &str) -> anyhow::Result<CanvasData> {
    let board: CanvasData = serde_json::from_str(source)?;
    board.validate()?;
    Ok(board)
}

/// Merge against saved source so foreign extensions survive edits.
pub fn encode(data: &CanvasData, original_content: &str) -> anyhow::Result<String> {
    data.validate()?;
    let mut output = serde_json::to_value(data)?;
    if !original_content.trim().is_empty() {
        let mut original: serde_json::Value = serde_json::from_str(original_content)?;
        for collection in ["nodes", "edges"] {
            let previous: std::collections::HashMap<_, _> = original[collection]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|item| Some((item["id"].as_str()?, item)))
                .collect();
            for item in output[collection].as_array_mut().into_iter().flatten() {
                if let Some(old) = item["id"].as_str().and_then(|id| previous.get(id))
                    && old["type"] == item["type"]
                    && let Some(mut fields) = old.as_object().cloned()
                {
                    // Absent titles are deliberate deletions; other unmodeled fields survive.
                    if collection == "nodes"
                        && matches!(item["type"].as_str(), Some("text" | "file" | "link"))
                    {
                        fields.remove("title");
                    }
                    fields.extend(item.as_object().cloned().unwrap_or_default());
                    *item = serde_json::Value::Object(fields);
                }
            }
        }
        if let Some(fields) = original.as_object_mut() {
            fields.extend(output.as_object().cloned().unwrap_or_default());
            output = original;
        }
    }
    serde_json::to_string_pretty(&output).map_err(Into::into)
}

#[test]
fn no_layout_and_stable_extensions() {
    let source = r#"{"extra":42,"nodes":[{"id":"a","type":"text","x":0,"y":0,"width":20,"height":10,"text":"First","title":"Old","other":1}],"edges":[]}"#;
    let mut board = decode(source).unwrap();
    assert_eq!(board.nodes[0].pos(), (0., 0.));
    board.nodes[0].set_title(None);
    let next = encode(&board, source).unwrap();
    let value: serde_json::Value = serde_json::from_str(&next).unwrap();
    assert_eq!(value["extra"], 42);
    assert_eq!(value["nodes"][0]["other"], 1);
    assert!(value["nodes"][0].get("title").is_none());
    assert_eq!(decode(&next).unwrap(), board);
}
