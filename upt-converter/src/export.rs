use std::fmt::Write;

use crate::model::{Collection, Question, QuestionType};

/// Reverse of `conversion`: renders a [`Collection`] as a Unipoll `.upt`
/// export document that Unipoll (and this crate) can import again.
///
/// The output mirrors real Unipoll exports field-for-field, including the
/// boilerplate elements Unipoll emits but this crate never reads.
/// flutter_rust_bridge:ignore
pub fn export(collection: &Collection) -> String {
    let mut w = Writer::new();

    w.line(r#"<?xml version="1.0" encoding="utf-16"?>"#);
    w.open(r#"<unipoll_export templateVersion="30.1.2.1" type="Folder" version="2">"#);
    w.open(concat!(
        r#"<Folder xmlns:xsd="http://www.w3.org/2001/XMLSchema" "#,
        r#"xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">"#
    ));
    w.text_element("Title", &collection.name);
    w.line("<Description />");

    if collection.folders.is_empty() {
        w.line("<Folders />");
    } else {
        w.open("<Folders>");
        for folder in &collection.folders {
            w.open("<Folder>");
            w.text_element("Title", &folder.name);
            w.line("<Description />");
            w.line("<Folders />");
            if folder.questions.is_empty() {
                w.line("<Questions />");
            } else {
                w.open("<Questions>");
                for question in &folder.questions {
                    write_question(&mut w, question);
                }
                w.close("</Questions>");
            }
            w.close("</Folder>");
        }
        w.close("</Folders>");
    }

    w.line("<Questions />");
    w.close("</Folder>");
    w.close("</unipoll_export>");

    w.finish()
}

/// Renders a [`Collection`] as `.upt` file bytes: UTF-16LE without a BOM,
/// exactly as Unipoll writes them.
pub fn export_utf16(collection: Collection) -> Vec<u8> {
    export(&collection)
        .encode_utf16()
        .flat_map(|unit| unit.to_le_bytes())
        .collect()
}

fn unipol_type(question_type: QuestionType) -> &'static str {
    match question_type {
        QuestionType::ExactText => "Egysoros_szoveg",
        QuestionType::SingleAnswer => "Lista_egy_valaszthato_ertekkel_",
        QuestionType::MultipleAnswers => "Lista_tobb_valaszthato_ertekkel_",
        QuestionType::Table => "Tablazat_soronkent_egy_lehetseges_valasszal",
        QuestionType::Group => "Csoportokba_rendezes",
    }
}

/// ValueSet `QuestionTypeId` as observed in real exports.
fn value_set_type_id(question_type: QuestionType) -> &'static str {
    match question_type {
        QuestionType::ExactText => "0",
        QuestionType::SingleAnswer => "110007",
        QuestionType::MultipleAnswers => "110008",
        QuestionType::Table => "110012",
        QuestionType::Group => "110023",
    }
}

fn write_question(w: &mut Writer, question: &Question) {
    let t = question.question_type;

    w.open(&format!(
        concat!(
            r#"<Question Order="{}" Required="false" Type="{}" "#,
            r#"SkipNumbering="true" IsAddAnswerFromFiller="false">"#
        ),
        w.next_order(),
        unipol_type(t),
    ));

    w.line("<OtherOptionVisible>false</OtherOptionVisible>");
    w.line("<ColumnNum>-1</ColumnNum>");
    let correct_answer_value = if t == QuestionType::Group { "1" } else { "0" };
    w.line(&format!(
        "<CorrectAnswerValue>{}</CorrectAnswerValue>",
        correct_answer_value
    ));
    w.line("<InCorrectAnswerValue>0</InCorrectAnswerValue>");
    w.line("<Currency>0</Currency>");
    w.line("<QuestionEvaluation>281000</QuestionEvaluation>");
    w.open("<Measure>");
    write_resource(w, "", ResourceStyle::WebControl);
    w.close("</Measure>");
    w.line("<AllItemsRequired>false</AllItemsRequired>");
    w.line("<Decimals>-1</Decimals>");
    w.line("<Percentage>false</Percentage>");
    w.line("<MaxAnswers>-1</MaxAnswers>");
    let max_length = if t == QuestionType::Group { "4000" } else { "255" };
    w.line(&format!("<MaxLength>{}</MaxLength>", max_length));
    match t {
        QuestionType::SingleAnswer => w.line("<Format>Radiogombok</Format>"),
        _ => w.line(r#"<Format xsi:nil="true" />"#),
    }
    let scale = if t == QuestionType::ExactText { "1" } else { "-1" };
    w.line(&format!("<Scale>{}</Scale>", scale));
    w.line(r#"<SurveyParameterName xsi:nil="true" />"#);
    w.line("<MaxValue />");
    w.line("<MinValue />");
    w.line("<DefaultValue />");
    w.open("<Description>");
    write_resource(w, "", ResourceStyle::Nil);
    w.close("</Description>");
    w.open("<Title>");
    write_resource(w, &question.text, ResourceStyle::Nil);
    w.close("</Title>");

    // Table options live on DimensionX, Group options on DimensionY, and the
    // answers themselves always on PredefinedAnswers (except free text).
    match t {
        QuestionType::Table => {
            write_value_set(w, "DimensionX", t, &question.possible_options);
            w.line("<DimensionY />");
        }
        QuestionType::Group => {
            w.line("<DimensionX />");
            write_value_set(w, "DimensionY", t, &question.possible_options);
        }
        _ => {
            w.line("<DimensionX />");
            w.line("<DimensionY />");
        }
    }
    let predefined_ids = if t == QuestionType::ExactText {
        w.line("<PredefinedAnswers />");
        vec![]
    } else {
        write_value_set(w, "PredefinedAnswers", t, &question.possible_answers)
    };

    if matches!(
        t,
        QuestionType::SingleAnswer | QuestionType::MultipleAnswers
    ) {
        w.open("<OtherOptionText>");
        write_resource(w, "Egyéb", ResourceStyle::WebControl);
        w.close("</OtherOptionText>");
    }

    w.line("<ReuseableItems>false</ReuseableItems>");
    w.line("<IsUsingPartialPoints>false</IsUsingPartialPoints>");
    write_correct_answers(w, question, &predefined_ids);

    w.line("<ElementsAreHidden>false</ElementsAreHidden>");
    w.line("<QuestionTags />");
    w.line("<IsContactInfo>false</IsContactInfo>");
    w.line("<Radius>0</Radius>");
    w.line("<DifferenceValue>0</DifferenceValue>");
    w.line(r#"<QuestionImage xsi:nil="true" />"#);
    w.line("<CheckSpelling>false</CheckSpelling>");
    w.line("<IsPairing>false</IsPairing>");
    w.line("<DocumentId>-1</DocumentId>");
    w.line("<IsRandomAnswer>false</IsRandomAnswer>");
    w.line("<PartialAnswerValue>0</PartialAnswerValue>");

    w.close("</Question>");
}

fn write_correct_answers(w: &mut Writer, question: &Question, predefined_ids: &[u64]) {
    if question.question_type == QuestionType::ExactText {
        // Free-text questions carry one CorrectQuestionAnswer per accepted
        // answer; the legacy single_answer is only a fallback.
        let answers: Vec<&str> = if question.answer.text_answers.is_empty() {
            question
                .answer
                .single_answer
                .as_deref()
                .into_iter()
                .collect()
        } else {
            question
                .answer
                .text_answers
                .iter()
                .map(String::as_str)
                .collect()
        };
        for answer in answers {
            w.open("<CorrectQuestionAnswer>");
            w.line("<PointValue>0</PointValue>");
            w.text_element("TextAnswer", answer);
            w.close("</CorrectQuestionAnswer>");
        }
        return;
    }

    w.open("<CorrectQuestionAnswer>");
    w.line("<PointValue>0</PointValue>");
    w.line("<TextAnswer />");
    // Dimension1 counts answers within a group; only Group questions have
    // more than one "group" (Dimension2), everything else stays in group 0/…
    let mut per_group_count = std::collections::HashMap::new();
    for answer in &question.answer.answers {
        let (dimension_1, dimension_2, answer_id) = match question.question_type {
            // The axis swap from import, undone.
            QuestionType::Table => (
                answer.option_index + 1,
                answer.answer_index + 1,
                "0".to_string(),
            ),
            // Groups resolve by AnswerId, not dimensions; Dimension1 is a
            // running counter within the group.
            QuestionType::Group => {
                let counter = per_group_count.entry(answer.option_index).or_insert(0);
                *counter += 1;
                let id = predefined_ids
                    .get(answer.answer_index as usize)
                    .copied()
                    .unwrap_or(0);
                (*counter, answer.option_index + 1, id.to_string())
            }
            _ => (
                answer.answer_index + 1,
                answer.option_index + 1,
                "0".to_string(),
            ),
        };
        w.open("<CorrectQuestionComplexAnswer>");
        w.line("<PointValue>0</PointValue>");
        w.line(&format!("<Dimension1>{}</Dimension1>", dimension_1));
        w.line(&format!("<Dimension2>{}</Dimension2>", dimension_2));
        w.line("<TextAnswer />");
        w.line(&format!("<AnswerId>{}</AnswerId>", answer_id));
        w.close("</CorrectQuestionComplexAnswer>");
    }
    w.close("</CorrectQuestionAnswer>");
}

/// Writes a `<DimensionX>`/`<DimensionY>`/`<PredefinedAnswers>` value set and
/// returns the generated `<Id>` of each value, so Group answers can point at
/// them via `AnswerId`.
fn write_value_set(
    w: &mut Writer,
    element: &str,
    question_type: QuestionType,
    values: &[String],
) -> Vec<u64> {
    if values.is_empty() {
        w.line(&format!("<{} />", element));
        return vec![];
    }

    w.open(&format!("<{}>", element));
    w.open(&format!(
        r#"<ValueSet QuestionTypeId="{}">"#,
        value_set_type_id(question_type)
    ));
    w.line(&format!("<Id>{}</Id>", w.next_id()));
    w.line("<Name />");
    w.open("<Values>");
    let mut ids = Vec::with_capacity(values.len());
    for (order, value) in values.iter().enumerate() {
        w.open(&format!(
            concat!(
                r#"<Value Order="{}" Value="0" SurveyId="0" "#,
                r#"DefaultLCID="0" IsRespondentAnswer="false">"#
            ),
            order
        ));
        let text_id = w.next_id();
        let id = w.next_id();
        ids.push(id);
        w.line(&format!("<Id>{}</Id>", id));
        w.line(r#"<ValueNullable xsi:nil="true" />"#);
        w.line("<Description />");
        w.line(&format!("<Text>{}</Text>", text_id));
        w.open("<ResourceText>");
        write_resource(w, value, ResourceStyle::Nil);
        w.close("</ResourceText>");
        w.close("</Value>");
    }
    w.close("</Values>");
    w.close("</ValueSet>");
    w.close(&format!("</{}>", element));
    ids
}

/// The two `<Resource>` flavors Unipoll emits: title/answer resources carry
/// nil-attributed metadata, control resources an empty WebControlId and a
/// concrete ResourceType.
enum ResourceStyle {
    Nil,
    WebControl,
}

fn write_resource(w: &mut Writer, text: &str, style: ResourceStyle) {
    w.open("<Resource>");
    w.text_element("Text", text);
    w.line("<LCIDName>hu-HU</LCIDName>");
    match style {
        ResourceStyle::Nil => {
            w.line(r#"<WebControlId xsi:nil="true" />"#);
            w.line(r#"<ResourceType xsi:nil="true" />"#);
        }
        ResourceStyle::WebControl => {
            w.line("<WebControlId />");
            w.line("<ResourceType>294001</ResourceType>");
        }
    }
    w.close("</Resource>");
}

/// Indented XML writer with the id/order counters the document needs.
/// Deterministic synthetic ids: Unipoll only needs them to be internally
/// consistent (Group `AnswerId` referencing a predefined answer `Id`).
struct Writer {
    out: String,
    indent: usize,
    id: std::cell::Cell<u64>,
    order: std::cell::Cell<u64>,
}

impl Writer {
    fn new() -> Writer {
        Writer {
            out: String::new(),
            indent: 0,
            id: std::cell::Cell::new(100_000_000),
            order: std::cell::Cell::new(0),
        }
    }

    fn next_id(&self) -> u64 {
        self.id.set(self.id.get() + 2);
        self.id.get()
    }

    fn next_order(&self) -> u64 {
        self.order.set(self.order.get() + 1);
        self.order.get()
    }

    fn line(&mut self, content: &str) {
        for _ in 0..self.indent {
            self.out.push_str("  ");
        }
        self.out.push_str(content);
        self.out.push_str("\r\n");
    }

    fn open(&mut self, tag: &str) {
        self.line(tag);
        self.indent += 1;
    }

    fn close(&mut self, tag: &str) {
        self.indent -= 1;
        self.line(tag);
    }

    fn text_element(&mut self, name: &str, text: &str) {
        if text.is_empty() {
            self.line(&format!("<{} />", name));
        } else {
            let mut element = String::new();
            write!(element, "<{}>{}</{}>", name, escape(text), name).unwrap();
            self.line(&element);
        }
    }

    fn finish(self) -> String {
        self.out
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use crate::conversion::convert_raw;
    use crate::model::{Answer, AnswerWrapper, Collection, Folder, Question, QuestionType};

    use super::*;

    fn round_trip(collection: &Collection) -> Result<Collection, Box<dyn Error>> {
        let xml = export(collection).replace("utf-16", "utf-8");
        let reimported = Collection::new(&collection.name, convert_raw(&xml)?)?;
        Ok(reimported)
    }

    /// The exported wrapper folder comes back as an empty folder on import;
    /// only the folders with questions are compared.
    fn non_empty_folders(collection: Collection) -> Vec<Folder> {
        collection
            .folders
            .into_iter()
            .filter(|f| !f.questions.is_empty())
            .collect()
    }

    #[test]
    fn round_trips_real_exports() -> Result<(), Box<dyn Error>> {
        for content in [
            include_str!("../assets/normalized/other.xml"),
            include_str!("../assets/normalized/grouping.xml"),
        ] {
            let original = Collection::new("teszt", convert_raw(content)?)?;
            let reimported = round_trip(&original)?;

            assert_eq!(
                serde_json::to_value(non_empty_folders(original))?,
                serde_json::to_value(non_empty_folders(reimported))?,
            );
        }
        Ok(())
    }

    #[test]
    fn round_trips_all_question_types() -> Result<(), Box<dyn Error>> {
        let questions = vec![
            Question {
                text: "Helyes válasz? <&>".to_string(),
                question_type: QuestionType::ExactText,
                possible_answers: vec![],
                possible_options: vec![],
                answer: AnswerWrapper {
                    single_answer: Some("helyes".to_string()),
                    text_answers: vec!["helyes".to_string(), "jó".to_string()],
                    answers: vec![],
                },
            },
            Question {
                text: "Egyszeres".to_string(),
                question_type: QuestionType::SingleAnswer,
                possible_answers: vec!["A".to_string(), "B".to_string(), "C".to_string()],
                possible_options: vec![],
                answer: AnswerWrapper {
                    single_answer: None,
                    text_answers: vec![],
                    answers: vec![Answer {
                        answer_index: 2,
                        option_index: -1,
                    }],
                },
            },
            Question {
                text: "Többszörös".to_string(),
                question_type: QuestionType::MultipleAnswers,
                possible_answers: vec!["A".to_string(), "B".to_string(), "C".to_string()],
                possible_options: vec![],
                answer: AnswerWrapper {
                    single_answer: None,
                    text_answers: vec![],
                    answers: vec![
                        Answer {
                            answer_index: 0,
                            option_index: -1,
                        },
                        Answer {
                            answer_index: 2,
                            option_index: -1,
                        },
                    ],
                },
            },
            Question {
                text: "Táblázat".to_string(),
                question_type: QuestionType::Table,
                possible_answers: vec!["1".to_string(), "2".to_string()],
                possible_options: vec!["A".to_string(), "B".to_string()],
                answer: AnswerWrapper {
                    single_answer: None,
                    text_answers: vec![],
                    answers: vec![
                        Answer {
                            answer_index: 0,
                            option_index: 1,
                        },
                        Answer {
                            answer_index: 1,
                            option_index: 0,
                        },
                    ],
                },
            },
            Question {
                text: "Csoportosítás".to_string(),
                question_type: QuestionType::Group,
                possible_answers: vec![
                    "Magyarország".to_string(),
                    "Kína".to_string(),
                    "Egyiptom".to_string(),
                ],
                possible_options: vec!["Európa".to_string(), "Ázsia".to_string()],
                answer: AnswerWrapper {
                    single_answer: None,
                    text_answers: vec![],
                    answers: vec![
                        Answer {
                            answer_index: 0,
                            option_index: 0,
                        },
                        Answer {
                            answer_index: 1,
                            option_index: 1,
                        },
                        Answer {
                            answer_index: 2,
                            option_index: 0,
                        },
                    ],
                },
            },
        ];

        let original = Collection {
            name: "Minden típus".to_string(),
            folders: vec![
                Folder {
                    name: "Első csoport".to_string(),
                    questions: questions,
                },
                Folder {
                    name: "Üres csoport".to_string(),
                    questions: vec![],
                },
            ],
        };

        let reimported = round_trip(&original)?;

        assert_eq!(
            serde_json::to_value(non_empty_folders(original))?,
            serde_json::to_value(non_empty_folders(reimported))?,
        );
        Ok(())
    }

    #[test]
    fn exports_utf16_without_bom() {
        let collection = Collection {
            name: "Teszt".to_string(),
            folders: vec![],
        };
        let bytes = export_utf16(collection);
        // "<?" in UTF-16LE, no BOM — just like real Unipoll exports.
        assert_eq!(&bytes[..4], &[0x3c, 0x00, 0x3f, 0x00]);
    }
}
