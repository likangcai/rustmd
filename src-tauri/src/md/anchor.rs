use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockAnchor {
    pub start_line: usize,
    pub end_line: usize,
    pub html_id: String,
}
