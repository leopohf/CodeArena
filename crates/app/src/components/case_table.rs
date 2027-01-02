//! The cases of a draft, to review them.

use codearena_core::exercises::model::TestCase;
use gpui_kit::base::{Table, TableBody, TableCell, TableHead, TableHeader, TableRow};
use gpui_kit::component::label::Label;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::theme::tokens;

/// A column, and its width unless it shares what the others leave.
pub type Column = (&'static str, Option<f32>);

/// `rows` are the cells of each case, one for each column.
pub fn case_table(columns: &[Column], rows: Vec<Vec<AnyElement>>, cx: &App) -> impl IntoElement {
    let t = tokens(cx);
    let widths: Vec<_> = columns.iter().map(|column| column.1).collect();
    let sized = move |cell: TableCell, i: usize| match widths[i] {
        Some(width) => cell.flex_none().w(px(width)),
        None => cell.flex_1().w(px(0.)).min_w_0(),
    };
    Table::new("draft-cases")
        .accessibility_label("Casos de prueba")
        .row_count(rows.len() + 1)
        .column_count(columns.len())
        .w_full()
        .child(
            TableHeader::new("draft-cases-head").child(
                TableRow::new("draft-cases-head-row", 1)
                    .flex()
                    .border_b_1()
                    .border_color(t.border)
                    .text_size(px(12.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(t.text_muted)
                    .children(columns.iter().enumerate().map(|(i, (name, width))| {
                        // Names a column of controls only for screen readers.
                        let shown = !matches!(*name, "Añadir" | "Quitar");
                        TableHead::new(("draft-column", i), i + 1)
                            .aria_label(*name)
                            .px(px(12.))
                            .py(px(8.))
                            .map(|cell| match width {
                                Some(width) => cell.flex_none().w(px(*width)),
                                None => cell.flex_1().w(px(0.)).min_w_0(),
                            })
                            .when(shown, |cell| cell.child(*name))
                    })),
            ),
        )
        .child(
            TableBody::new("draft-cases-body").children(rows.into_iter().enumerate().map(
                move |(ix, cells)| {
                    let sized = sized.clone();
                    TableRow::new(("draft-case", ix), ix + 2)
                        .flex()
                        .items_center()
                        .border_b_1()
                        .border_color(t.divider)
                        .children(cells.into_iter().enumerate().map(move |(i, content)| {
                            sized(TableCell::new(("draft-cell", i), i + 1), i)
                                .px(px(12.))
                                .py(px(6.))
                                .child(content)
                        }))
                },
            )),
        )
}

/// The input and the expected value of a case.
pub fn case_values(case: &TestCase, cx: &App) -> [AnyElement; 2] {
    let value = |id: &'static str, text: String| {
        Label::new(text)
            .id(id)
            .font_family(cx.theme().mono_font_family.clone())
            .text_size(px(13.))
            .into_any_element()
    };
    [
        value("input", crate::logic::generation::show_input(case)),
        value("expected", case.expected.to_string()),
    ]
}
