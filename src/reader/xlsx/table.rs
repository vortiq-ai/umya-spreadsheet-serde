use quick_xml::{
    Reader,
    events::Event,
};

use super::{
    XlsxError,
    driver::get_attribute_value,
};
use crate::structs::{
    ShowColumn,
    ShowStripes,
    Table,
    TableColumn,
    TableStyleInfo,
    Worksheet,
    XlsxErrorKind,
    raw::RawFile,
};

pub(crate) fn read(worksheet: &mut Worksheet, table_file: &RawFile) -> Result<(), XlsxError> {
    let data = std::io::Cursor::new(table_file.file_data());
    let mut reader =
        Reader::from_reader(crate::reader::spreadsheet_xml::SpreadsheetXml::open(data)?);
    reader.config_mut().trim_text(false);
    let mut buf = Vec::new();
    let mut table = Table::default();
    let mut table_column = TableColumn::default();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Empty(ref e)) => match e.name().into_inner() {
                b"tableColumn" => {
                    table_column = TableColumn::default();
                    for attr in e.attributes().with_checks(false).flatten() {
                        match attr.key.0 {
                            b"id" => {
                                table_column.set_id(parse_id(&get_attribute_value(&attr)?)?);
                            }
                            b"name" => {
                                let attr_val = get_attribute_value(&attr)?;
                                table_column.set_name(attr_val);
                            }
                            b"totalsRowLabel" => {
                                let attr_val = get_attribute_value(&attr)?;
                                table_column.set_totals_row_label_str(&attr_val);
                            }
                            b"totalsRowFunction" => {
                                let attr_val = get_attribute_value(&attr)?;
                                table_column.set_totals_row_function_str(&attr_val);
                            }
                            _ => {}
                        }
                    }
                    // add column to table (if it has a name)
                    if !table_column.name().is_empty() {
                        table.add_column(table_column);
                        table_column = TableColumn::default();
                    }
                }
                b"tableStyleInfo" => {
                    let mut name = String::new();
                    let mut show_first_col = ShowColumn::Hide;
                    let mut show_last_col = ShowColumn::Hide;
                    let mut show_row_stripes = ShowStripes::Hide;
                    let mut show_col_stripes = ShowStripes::Hide;
                    for attr in e.attributes().with_checks(false).flatten() {
                        let attr_val = get_attribute_value(&attr)?;
                        match attr.key.0 {
                            b"name" => {
                                name = quick_xml::escape::unescape(&attr_val)?.into_owned();
                            }
                            b"showFirstColumn" => {
                                if attr_val == "1" {
                                    show_first_col = ShowColumn::Show;
                                }
                            }
                            b"showLastColumn" => {
                                if attr_val == "1" {
                                    show_last_col = ShowColumn::Show;
                                }
                            }
                            b"showRowStripes" => {
                                if attr_val == "1" {
                                    show_row_stripes = ShowStripes::Show;
                                }
                            }
                            b"showColumnStripes" => {
                                if attr_val == "1" {
                                    show_col_stripes = ShowStripes::Show;
                                }
                            }
                            _ => {}
                        }
                    }
                    table.set_style_info(Some(TableStyleInfo::new(
                        &name,
                        show_first_col,
                        show_last_col,
                        show_row_stripes,
                        show_col_stripes,
                    )));
                }
                _ if crate::reader::spreadsheet_xml::is_native_start(e, b"autoFilter") => {
                    table
                        .auto_filter_mut()
                        .set_attributes(&mut reader, e, true)
                        .map_err(crate::xml::xml_error)?;
                }
                _ => (),
            },
            Ok(Event::Start(ref e)) => match e.name().into_inner() {
                b"calculatedColumnFormula" => {
                    let mut buf = Vec::new();
                    let text = reader.read_text_into(e.name(), &mut buf).unwrap();
                    table_column.set_calculated_column_formula(
                        crate::helper::utils::unescape_xml_text(&text),
                    );
                }
                b"table" => {
                    for attr in e.attributes().with_checks(false).flatten() {
                        let attr_val = get_attribute_value(&attr)?;
                        match attr.key.0 {
                            b"id" => {
                                table.set_id(parse_id(&attr_val)?);
                            }
                            b"displayName" => {
                                table.set_display_name(&attr_val);
                            }
                            b"name" => {
                                table.set_name(&attr_val);
                            }
                            b"ref" => {
                                let area_coords: Vec<&str> = attr_val.split(':').collect();
                                if area_coords.len() == 2 {
                                    table.set_area((area_coords[0], area_coords[1]));
                                }
                            }
                            b"headerRowCount" => {
                                table.set_header_row_count_str(&attr_val);
                            }
                            b"totalsRowShown" => {
                                table.set_totals_row_shown_str(&attr_val);
                            }
                            b"totalsRowCount" => {
                                table.set_totals_row_count_str(&attr_val);
                            }
                            _ => {}
                        }
                    }
                }
                b"tableColumn" => {
                    table_column = TableColumn::default();
                    for attr in e.attributes().with_checks(false).flatten() {
                        match attr.key.0 {
                            b"id" => {
                                table_column.set_id(parse_id(&get_attribute_value(&attr)?)?);
                            }
                            b"name" => {
                                let attr_val = get_attribute_value(&attr)?;
                                table_column.set_name(attr_val);
                            }
                            b"totalsRowLabel" => {
                                let attr_val = get_attribute_value(&attr)?;
                                table_column.set_totals_row_label_str(&attr_val);
                            }
                            b"totalsRowFunction" => {
                                let attr_val = get_attribute_value(&attr)?;
                                table_column.set_totals_row_function_str(&attr_val);
                            }
                            _ => {}
                        }
                    }
                }
                _ if crate::reader::spreadsheet_xml::is_native_start(e, b"autoFilter") => {
                    table
                        .auto_filter_mut()
                        .set_attributes(&mut reader, e, false)
                        .map_err(crate::xml::xml_error)?;
                }
                _ => (),
            },
            Ok(Event::End(ref e)) => {
                if e.name().into_inner() == b"tableColumn" {
                    // add column to table (if it has a name)
                    if !table_column.name().is_empty() {
                        table.add_column(table_column);
                        table_column = TableColumn::default();
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(e.into()),
            _ => (),
        }
        buf.clear();
    }
    // add the table to the sheet (if a few sanity checks pass)
    if table.is_ok() {
        worksheet.add_table(table);
    }
    Ok(())
}

fn parse_id(value: &str) -> Result<u32, XlsxError> {
    value
        .trim_matches([' ', '\t', '\r', '\n'])
        .parse()
        .map_err(|_| {
            XlsxError::with_message(
                XlsxErrorKind::Xml,
                format!("invalid table identity: {value}"),
            )
        })
}
