use crate::{
    render::goes_on::GoesOn, render::marks::Marks, render::paint::Paint,
    render::styled_line::StyledLine,
};

/// `value`, already wrapped, beside `label`, each further row under the
/// first; the label alone when there is no value.
pub fn rows((label, marks): (&str, Marks), value: Vec<StyledLine>) -> Vec<StyledLine> {
    let indent = label.chars().count();
    let blank = " ".repeat(indent);
    let value = if value.is_empty() {
        vec![StyledLine::new()]
    } else {
        value
    };

    let rows = value.into_iter().enumerate().map(|(at, value)| {
        let mut row = StyledLine::new();
        let shown = if at == 0 { label } else { &blank };
        row.push(shown, marks, Paint::default(), None);
        for segment in value.segments() {
            row.push(segment.text, segment.marks, segment.paint, segment.link);
        }

        row.goes_on = value.goes_on.map(|on| GoesOn {
            indent: indent + on.indent,
            ..on
        });

        row
    });

    rows.collect()
}
