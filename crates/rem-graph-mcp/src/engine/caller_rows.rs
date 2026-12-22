use std::collections::HashSet;
use std::fmt::Write;

use rem_graph_core::file_class::is_test_file;
use rem_graph_core::types::{Edge, Node};

use super::CallDir;
use crate::node::{MAX_OUTPUT_LENGTH, cut_to_byte_budget, plural, truncate_output};

const TRUNCATED: &str = "\n\n... (output truncated)";
/// What the rows mean, said once per answer.
const LEGEND: &str = " (declarations; sample edges, not site counts)";
const BODY_LIMIT: usize = MAX_OUTPUT_LENGTH - TRUNCATED.len();

fn header(count: usize, files: usize, legend: bool) -> String {
    format!(
        "Shown: {count} caller{} in {files} file{}{}",
        plural(count),
        plural(files),
        if legend { LEGEND } else { "" }
    )
}

/// Append one definition's rows, with the legend when `legend` (the answer's
/// first). False means the response is already final.
pub(super) fn append(
    out: &mut String,
    nodes: &[Node],
    edges: &[Edge],
    legend: bool,
    has_tail: bool,
) -> bool {
    if out.len() > BODY_LIMIT {
        *out = cut_to_byte_budget(out, BODY_LIMIT, "");
        out.push_str(TRUNCATED);
        return false;
    }
    let start = out.len();
    let mut files = HashSet::with_capacity(nodes.len());
    let mut shown = 0;
    // The partition emits nodes in first-edge order, so one cursor suffices.
    let mut edges = edges.iter();
    let max_header = header(nodes.len(), nodes.len(), legend).len();
    for node in nodes {
        let before = out.len();
        write!(
            out,
            "\n- {} ({}) - {}",
            node.name,
            node.kind.as_str(),
            node.file_path
        )
        .unwrap();
        if node.start_line > 0 {
            write!(out, ":{}", node.start_line).unwrap();
        }
        if is_test_file(&node.file_path) {
            out.push_str(" [test path]");
        }
        if let Some(edge) = edges.find(|e| e.source == node.id) {
            write!(out, " [{}", edge.kind.as_str()).unwrap();
            if let Some(line) = edge.line.filter(|&line| line > 0) {
                write!(out, " L{line}").unwrap();
            }
            out.push(']');
        }
        let path = node.file_path.as_str();
        let new_file = files.insert(path);
        let budget = if !has_tail && shown + 1 == nodes.len() {
            MAX_OUTPUT_LENGTH
        } else {
            BODY_LIMIT
        };
        if out.len() + max_header > budget
            && out.len() + header(shown + 1, files.len(), legend).len() > budget
        {
            out.truncate(before);
            if new_file {
                files.remove(path);
            }
            break;
        }
        shown += 1;
    }
    if shown > 0 {
        out.insert_str(start, &header(shown, files.len(), legend));
    }
    if shown < nodes.len() {
        out.push_str(TRUNCATED);
        return false;
    }
    true
}

pub(super) fn finish(out: String, dir: CallDir) -> String {
    if out.len() <= MAX_OUTPUT_LENGTH {
        return out;
    }
    match dir {
        CallDir::Callers => cut_to_byte_budget(&out, MAX_OUTPUT_LENGTH, TRUNCATED),
        CallDir::Callees => truncate_output(&out),
    }
}
