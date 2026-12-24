//! Tables with their header row turned off, and the totals attributes of
//! table columns: what Excel writes is read, then written back as it was.
use std::io::{
    Cursor,
    Read,
    Write,
};

use umya_spreadsheet::{
    Table,
    TableColumn,
    Workbook,
    reader,
    writer,
};

/// Excel 365's table part for a table over A2:C4 whose header row is turned
/// off.
const NO_HEADER_ROW: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n",
    r#"<table xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" mc:Ignorable="xr xr3" xmlns:xr="http://schemas.microsoft.com/office/spreadsheetml/2014/revision" xmlns:xr3="http://schemas.microsoft.com/office/spreadsheetml/2016/revision3" id="1" xr:uid="{3DD7877C-5B27-4129-9C3D-92E1CDCD60F2}" name="T4" displayName="T4_" ref="A2:C4" headerRowCount="0" totalsRowShown="0"><tableColumns count="3"><tableColumn id="1" xr3:uid="{0E4E9E05-E936-4617-AA7E-3EA8CDAF5AC1}" name="Qty"/><tableColumn id="2" xr3:uid="{F19BF30A-8858-4F91-BABF-CBA612EB21E2}" name="Price"/><tableColumn id="3" xr3:uid="{C111D119-25F6-4C7F-BC8D-6AE98AED19B9}" name="Note"/></tableColumns><tableStyleInfo name="TableStyleMedium2" showFirstColumn="0" showLastColumn="0" showRowStripes="1" showColumnStripes="0"/></table>"#
);

/// Excel 365's table part for a table over A1:C5 with a totals row: a label
/// under Item, a sum under Qty and under Price.
const TOTALS_ROW: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n",
    r#"<table xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" mc:Ignorable="xr xr3" xmlns:xr="http://schemas.microsoft.com/office/spreadsheetml/2014/revision" xmlns:xr3="http://schemas.microsoft.com/office/spreadsheetml/2016/revision3" id="1" xr:uid="{CA447C04-EB0E-4851-AB41-9D62CC212904}" name="T2" displayName="T2_" ref="A1:C5" totalsRowCount="1"><autoFilter ref="A1:C4" xr:uid="{CA447C04-EB0E-4851-AB41-9D62CC212904}"/><tableColumns count="3"><tableColumn id="1" xr3:uid="{CB92EE1C-C458-481D-9DCC-38BB00224500}" name="Item" totalsRowLabel="Total"/><tableColumn id="2" xr3:uid="{C6C7187D-1103-4167-8A0C-3B09EED27148}" name="Qty" totalsRowFunction="sum"/><tableColumn id="3" xr3:uid="{17F3C7A4-408D-470F-9140-0D9E5DA3381C}" name="Price" totalsRowFunction="sum"/></tableColumns><tableStyleInfo name="TableStyleMedium2" showFirstColumn="0" showLastColumn="0" showRowStripes="1" showColumnStripes="0"/></table>"#
);

/// A column's name, totalsRowLabel and totalsRowFunction, as written.
type Totals<'a> = (&'a str, Option<&'a str>, Option<&'a str>);

fn write(book: &Workbook) -> Vec<u8> {
    let mut bytes = Vec::new();
    writer::xlsx::write_writer(book, &mut bytes).unwrap();
    bytes
}

fn table_xml(bytes: &[u8]) -> String {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    archive
        .by_name("xl/tables/table1.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    xml
}

fn table(name: &str, area: (&str, &str)) -> Table {
    let mut table = Table::new(name, area);
    for column in ["Item", "Qty", "Price"] {
        table.add_column(TableColumn::new(column));
    }
    table
}

/// A book with one table over `area`, its table part swapped for `part`,
/// read back.
fn imported(area: (&str, &str), part: &str) -> Workbook {
    let mut book = umya_spreadsheet::new_file();
    book.sheet_mut(0)
        .unwrap()
        .add_table(table("Placeholder", area));
    let mut source = zip::ZipArchive::new(Cursor::new(write(&book))).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut entry = source.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if entry.name().unwrap() == "xl/tables/table1.xml" {
            bytes = part.as_bytes().to_vec();
        }
        output
            .start_file(
                entry.name().unwrap(),
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    let bytes = output.finish().unwrap().into_inner();
    reader::xlsx::read_reader(Cursor::new(bytes), true).unwrap()
}

/// The value of `key` in the start tag `tag`, if the tag carries one.
fn attribute<'a>(tag: &'a str, key: &str) -> Option<&'a str> {
    let pattern = format!(" {key}=\"");
    let start = tag.find(&pattern)? + pattern.len();
    let end = start + tag[start..].find('"')?;
    Some(&tag[start..end])
}

/// Each `<name ...>` start tag in `xml`.
fn start_tags<'a>(xml: &'a str, name: &str) -> Vec<&'a str> {
    let open = format!("<{name} ");
    xml.match_indices(&open)
        .map(|(at, _)| {
            let tag = &xml[at..];
            &tag[..=tag.find('>').unwrap()]
        })
        .collect()
}

fn totals(xml: &str) -> Vec<Totals<'_>> {
    start_tags(xml, "tableColumn")
        .into_iter()
        .map(|tag| {
            (
                attribute(tag, "name").unwrap(),
                attribute(tag, "totalsRowLabel"),
                attribute(tag, "totalsRowFunction"),
            )
        })
        .collect()
}

/// A table's area, name, display name and column names.
fn shape(table: &Table) -> (String, &str, &str, Vec<&str>) {
    (
        format!("{}:{}", table.area().0, table.area().1),
        table.name(),
        table.display_name(),
        table.columns().iter().map(TableColumn::name).collect(),
    )
}

#[test]
fn excel_table_without_a_header_row_writes_header_row_count_zero_back() {
    let xml = table_xml(&write(&imported(("A2", "C4"), NO_HEADER_ROW)));
    let tag = start_tags(&xml, "table")[0];
    assert_eq!(
        attribute(tag, "headerRowCount"),
        Some("0"),
        "R1: the header row stays off: {tag}"
    );
}

#[test]
fn excel_table_without_a_header_row_keeps_its_area_and_column_names() {
    let book = imported(("A2", "C4"), NO_HEADER_ROW);
    let reread = reader::xlsx::read_reader(Cursor::new(write(&book)), true).unwrap();
    for book in [&book, &reread] {
        assert_eq!(
            shape(&book.sheet(0).unwrap().tables()[0]),
            (
                "A2:C4".to_string(),
                "T4",
                "T4_",
                vec!["Qty", "Price", "Note"]
            ),
            "R2: the table keeps its area and its names"
        );
    }
}

#[test]
fn new_table_columns_write_no_totals_attributes() {
    let mut book = umya_spreadsheet::new_file();
    book.sheet_mut(0)
        .unwrap()
        .add_table(table("Sales", ("A1", "C4")));
    let xml = table_xml(&write(&book));
    let want: [Totals<'_>; 3] = [
        ("Item", None, None),
        ("Qty", None, None),
        ("Price", None, None),
    ];
    assert_eq!(
        totals(&xml),
        want,
        "R3: an unset totals attribute is not written"
    );
}

#[test]
fn excel_totals_attributes_are_written_back_only_where_set() {
    let xml = table_xml(&write(&imported(("A1", "C5"), TOTALS_ROW)));
    let want: [Totals<'_>; 3] = [
        ("Item", Some("Total"), None),
        ("Qty", None, Some("sum")),
        ("Price", None, Some("sum")),
    ];
    assert_eq!(
        totals(&xml),
        want,
        "R4: the totals attributes are written back as Excel wrote them"
    );
}

/// The table part written for a book holding `table` alone.
fn written(table: Table) -> String {
    let mut book = umya_spreadsheet::new_file();
    book.sheet_mut(0).unwrap().add_table(table);
    table_xml(&write(&book))
}

#[test]
fn a_new_table_has_one_header_row_and_writes_no_header_row_count() {
    let new = table("Sales", ("A1", "C4"));
    assert_eq!(new.header_row_count(), 1, "N1: one header row");
    let xml = written(new);
    assert_eq!(
        attribute(start_tags(&xml, "table")[0], "headerRowCount"),
        None,
        "N1: one header row writes no attribute"
    );
}

#[test]
fn a_table_without_a_header_row_writes_header_row_count_zero_and_no_filter() {
    let mut new = table("Sales", ("A2", "C4"));
    new.set_header_row_count(0);
    let xml = written(new);
    assert_eq!(
        (
            attribute(start_tags(&xml, "table")[0], "headerRowCount"),
            xml.contains("<autoFilter"),
        ),
        (Some("0"), false),
        "N2: no header row, and so no filter"
    );
}

#[test]
fn a_table_without_a_header_row_refuses_a_column_inserted_inside_it() {
    let mut book = imported(("A2", "C4"), NO_HEADER_ROW);
    let sheet = book.sheet_mut(0).unwrap();
    sheet.cell_mut("B2").set_value("b2");
    sheet.insert_new_column("B", 1);
    assert_eq!(
        (
            shape(&sheet.tables()[0]),
            sheet.cell("B2").map(|cell| cell.value().into_owned()),
        ),
        (
            (
                "A2:C4".to_string(),
                "T4",
                "T4_",
                vec!["Qty", "Price", "Note"]
            ),
            Some("b2".to_string()),
        ),
        "N4: the insert is refused whole"
    );
}

#[test]
fn a_table_without_a_header_row_refuses_a_row_inserted_above_it() {
    let mut book = imported(("A2", "C4"), NO_HEADER_ROW);
    let sheet = book.sheet_mut(0).unwrap();
    sheet.cell_mut("A2").set_value("a2");
    sheet.insert_new_row(1, 1);
    assert_eq!(
        (
            shape(&sheet.tables()[0]).0,
            sheet.cell("A2").map(|cell| cell.value().into_owned()),
        ),
        ("A2:C4".to_string(), Some("a2".to_string())),
        "N5: the insert above the table is refused whole"
    );
}
