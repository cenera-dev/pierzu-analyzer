//! The evaluation as a self-contained HTML page, and as a short table for the terminal.

use super::scores::{CheckScore, INFO_DROP_PERCENT, TARGET_PERCENT, percent_of};
use super::{Evaluation, TriageRow};
use crate::evaluation::cases::CaseOutcome;
use crate::evaluation::real_findings::RealFinding;
use std::fmt::Write as _;

const STYLE: &str = "\
:root{--text:#1d1d1f;--muted:#5f6368;--page:#ffffff;--line:#d9d9de;--head:#f3f3f6;--good:#1b7f3b;--bad:#b3261e}
@media (prefers-color-scheme:dark){:root{--text:#e8e8ea;--muted:#a0a0a8;--page:#17171a;--line:#3a3a40;--head:#232328;--good:#6fd08c;--bad:#ff8a80}}
body{font:15px/1.5 system-ui,sans-serif;color:var(--text);background:var(--page);margin:0 auto;max-width:1100px;padding:16px}
table{border-collapse:collapse;width:100%;margin:8px 0 24px;font-size:14px}
th,td{border:1px solid var(--line);padding:4px 8px;text-align:left;vertical-align:top}
th{background:var(--head)}
.wrap{overflow-x:auto}
.good{color:var(--good)}.bad{color:var(--bad)}.muted{color:var(--muted)}
code{font-size:13px}
";

pub fn html(evaluation: &Evaluation) -> String {
    let mut page = String::new();
    let _ = write!(
        page,
        "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
         <title>Pierzu evaluation</title><style>{STYLE}</style></head><body>\n\
         <h1>Pierzu evaluation</h1>\n<p>Pierzu {}. Target per check: {TARGET_PERCENT}% of the planted defects caught \
         (recall) and {TARGET_PERCENT}% of the findings on real code right (precision; a doubtful finding counts as \
         wrong). A Warning or Error check below the target is fixed or becomes Info; an Info check below \
         {INFO_DROP_PERCENT}% precision is dropped. Negative cases that fired are shown, but the verdict does not count them.</p>\n",
        env!("CARGO_PKG_VERSION")
    );
    page.push_str(&section("Checks", &score_table(&evaluation.scores)));
    page.push_str(&section(
        "Planted defects not caught",
        &missed_table(&evaluation.cases),
    ));
    page.push_str(&section(
        "Reports beyond the planted defects",
        &extra_table(&evaluation.cases),
    ));
    page.push_str(&section(
        "Findings on real code",
        &real_table(&evaluation.real_findings),
    ));
    page.push_str(&section(
        "Precision of the other metrics, from the triage",
        &triage_table(&evaluation.triage),
    ));
    page.push_str(&section("All cases", &case_table(&evaluation.cases)));
    if !evaluation.failures.is_empty() {
        let rows = evaluation
            .failures
            .iter()
            .map(|failure| vec![escape(failure)])
            .collect();
        page.push_str(&section("Not evaluated", &table(&["what failed"], rows)));
    }
    page.push_str("</body></html>\n");
    page
}

pub fn summary(scores: &[CheckScore]) -> String {
    let mut text = String::from(
        "| check | recall | negatives fired | precision | verdict |\n|---|---|---|---|---|\n",
    );
    for score in scores {
        let _ = writeln!(
            text,
            "| {} | {} | {}/{} | {} | {} |",
            score.check,
            share(score.caught(), score.planted),
            score.negative_cases_fired,
            score.negative_cases,
            share(score.real_right, score.real_labelled),
            score.verdict()
        );
    }
    text
}

fn section(title: &str, body: &str) -> String {
    format!("<h2>{}</h2>\n{body}", escape(title))
}

fn table(headers: &[&str], rows: Vec<Vec<String>>) -> String {
    if rows.is_empty() {
        return "<p class=\"muted\">None.</p>\n".to_owned();
    }
    let mut html = String::from("<div class=\"wrap\"><table><tr>");
    for header in headers {
        let _ = write!(html, "<th>{}</th>", escape(header));
    }
    html.push_str("</tr>\n");
    for row in rows {
        html.push_str("<tr>");
        for cell in row {
            let _ = write!(html, "<td>{cell}</td>");
        }
        html.push_str("</tr>\n");
    }
    html.push_str("</table></div>\n");
    html
}

fn score_table(scores: &[CheckScore]) -> String {
    let rows = scores
        .iter()
        .map(|score| {
            vec![
                code(&score.check),
                escape(score.weight.map_or("", |weight| weight.as_str())),
                against_target(score.caught(), score.planted),
                score.caught_by_others.to_string(),
                format!("{} of {}", score.negative_cases_fired, score.negative_cases),
                score.extra_reports.to_string(),
                against_target(score.real_right, score.real_labelled),
                score.real_unlabelled.to_string(),
                escape(&score.verdict()),
            ]
        })
        .collect();
    let headers = [
        "check",
        "severity",
        "recall (planted caught)",
        "of them by another check",
        "negative cases that fired",
        "other reports in planted cases",
        "precision (right of labelled real findings)",
        "real findings not labelled",
        "verdict",
    ];
    table(&headers, rows)
}

fn missed_table(cases: &[CaseOutcome]) -> String {
    let rows = cases
        .iter()
        .flat_map(|case| {
            case.missed.iter().map(move |place| {
                vec![
                    code(&case.check),
                    escape(&case.name),
                    escape(&case.description),
                    code(&place.to_string()),
                ]
            })
        })
        .collect();
    table(&["check", "case", "planted defect", "where"], rows)
}

fn extra_table(cases: &[CaseOutcome]) -> String {
    let rows = cases
        .iter()
        .flat_map(|case| {
            let kind = if case.is_negative() {
                "negative"
            } else {
                "planted"
            };
            case.extra.iter().map(move |reported| {
                vec![
                    code(&case.check),
                    escape(&case.name),
                    kind.to_owned(),
                    code(&format!("{}:{}", reported.file, reported.line)),
                    escape(&reported.message),
                ]
            })
        })
        .collect();
    table(&["check", "case", "case kind", "where", "message"], rows)
}

fn real_table(findings: &[RealFinding]) -> String {
    let rows = findings
        .iter()
        .map(|finding| {
            let (label, why) = match &finding.label {
                Some(labelled) => (labelled.label.as_str(), escape(&labelled.why)),
                None => ("not labelled", String::new()),
            };
            vec![
                code(&finding.metric),
                escape(&finding.project),
                code(&format!("{}:{}", finding.file, finding.line)),
                code(&finding.unit),
                escape(&finding.message),
                label.to_owned(),
                why,
            ]
        })
        .collect();
    table(
        &[
            "check", "project", "where", "unit", "message", "label", "why",
        ],
        rows,
    )
}

fn triage_table(triage: &[TriageRow]) -> String {
    let rows = triage
        .iter()
        .map(|row| {
            vec![
                code(&row.metric),
                escape(&row.source),
                row.sampled.to_string(),
                format!("{} / {} / {}", row.right, row.wrong, row.doubtful),
                against_target(row.right, row.sampled),
            ]
        })
        .collect();
    table(
        &[
            "metric",
            "source",
            "sampled",
            "right / wrong / doubtful",
            "share right",
        ],
        rows,
    )
}

fn case_table(cases: &[CaseOutcome]) -> String {
    let rows = cases
        .iter()
        .map(|case| {
            let result = if case.is_negative() {
                pass_or_fail(case.extra.is_empty(), "silent", "fired")
            } else {
                pass_or_fail(case.missed.is_empty(), "caught", "missed")
            };
            vec![
                code(&case.check),
                escape(&case.name),
                escape(&case.description),
                result,
            ]
        })
        .collect();
    table(&["check", "case", "description", "result"], rows)
}

fn pass_or_fail(passed: bool, pass: &str, fail: &str) -> String {
    if passed {
        format!("<span class=\"good\">{pass}</span>")
    } else {
        format!("<span class=\"bad\">{fail}</span>")
    }
}

fn against_target(part: usize, whole: usize) -> String {
    match percent_of(part, whole) {
        Some(percent) => {
            let class = if percent >= TARGET_PERCENT {
                "good"
            } else {
                "bad"
            };
            format!("<span class=\"{class}\">{percent}%</span> ({part} of {whole})")
        }
        None => "<span class=\"muted\">not measured</span>".to_owned(),
    }
}

fn share(part: usize, whole: usize) -> String {
    match percent_of(part, whole) {
        Some(percent) => format!("{percent}% ({part}/{whole})"),
        None => "-".to_owned(),
    }
}

fn code(text: &str) -> String {
    format!("<code>{}</code>", escape(text))
}

fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            other => escaped.push(other),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_escaped() {
        assert_eq!(
            escape("a < b && \"c\" > d"),
            "a &lt; b &amp;&amp; &quot;c&quot; &gt; d"
        );
    }

    #[test]
    fn an_empty_table_says_none() {
        assert_eq!(table(&["a"], Vec::new()), "<p class=\"muted\">None.</p>\n");
    }

    #[test]
    fn shares_below_the_target_are_marked() {
        assert_eq!(
            against_target(9, 10),
            "<span class=\"good\">90%</span> (9 of 10)"
        );
        assert_eq!(
            against_target(8, 10),
            "<span class=\"bad\">80%</span> (8 of 10)"
        );
        assert_eq!(
            against_target(0, 0),
            "<span class=\"muted\">not measured</span>"
        );
    }
}
