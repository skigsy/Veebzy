// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: AGPL-3.0-only

use super::{index, layout, links, quotes, walk};
use std::fs;
use tempfile::tempdir;

#[test]
fn all_five_scaffolds_pass_fresh_eyes_check_and_index() {
    let layouts = [
        layout::LayoutKind::Workflow,
        layout::LayoutKind::Records,
        layout::LayoutKind::ResearchBase,
        layout::LayoutKind::TeamMap,
        layout::LayoutKind::CodebaseMap,
    ];

    for kind in layouts {
        let tmp = tempdir().unwrap();
        let created =
            layout::apply_scaffold(tmp.path(), kind, "Demo Project").expect("apply scaffold");
        assert!(!created.is_empty());

        // Second apply refuses to overwrite existing files.
        assert!(layout::apply_scaffold(tmp.path(), kind, "Demo Project").is_err());

        // Index generation creates INDEX.md cleanly.
        let rendered = index::write_index(tmp.path()).expect("write index");
        assert!(rendered.contains("# Project Index"));
        assert!(tmp.path().join("INDEX.md").is_file());

        // Fresh-eyes check passes with zero errors and zero broken links.
        let report = walk::check_project(tmp.path()).expect("walk check");
        assert!(
            !report.has_errors(),
            "layout {kind:?} failed walk check: {:?}",
            report.findings
        );
        assert_eq!(report.broken_links, 0);
    }
}

#[test]
fn links_catches_broken_markdown_and_step_inputs_and_exports_veebzy_graph() {
    let tmp = tempdir().unwrap();
    layout::apply_scaffold(tmp.path(), layout::LayoutKind::Workflow, "Briefing").unwrap();

    // Add a broken link and a missing step input.
    let step = tmp.path().join("Steps/01-gather/STEP.md");
    let mut content = fs::read_to_string(&step).unwrap();
    content.push_str("\nSee [missing note](../../Reference/missing.md).\n");
    content = content.replace(
        "- Reference: `../../Reference/README.md`",
        "- Reference: `../../Reference/README.md`, `../../Reference/gone.md`",
    );
    fs::write(&step, content).unwrap();

    let report = links::check_links(tmp.path()).unwrap();
    assert_eq!(report.broken.len(), 2);
    assert!(report.broken.iter().any(|b| b.kind == "markdown-link"));
    assert!(report.broken.iter().any(|b| b.kind == "step-input"));

    let graph_json = links::export_veebzy_graph_json(tmp.path(), &report, None).unwrap();
    assert!(graph_json.contains("\"components\""));
    assert!(graph_json.contains("\"connections\""));
    assert!(graph_json.contains("Steps/01-gather/STEP.md"));
}

#[test]
fn quotes_verifies_verbatim_quotes_and_catches_mismatches_and_avoid_terms() {
    let tmp = tempdir().unwrap();
    layout::apply_scaffold(tmp.path(), layout::LayoutKind::ResearchBase, "Interviews").unwrap();

    fs::write(
        tmp.path().join("Reference/avoid-terms.txt"),
        "# sensitive phrases\nProject Chimera\n",
    )
    .unwrap();
    fs::write(
        tmp.path().join("Sources/interview-01.md"),
        "# Interview 01\n\nWe shipped the local binary in two weeks, with zero external services.\n",
    )
    .unwrap();
    fs::write(
        tmp.path().join("Claims/fast-shipping.md"),
        "# Fast Shipping\n\n\
         > \u{201C}We shipped the local binary in two weeks, with zero external services.\u{201D} — [Interview 01](../Sources/interview-01.md)\n\
         > \"This quote was made up.\" — [Interview 01](../Sources/interview-01.md)\n\n\
         Internal codename Project Chimera should not appear.\n",
    )
    .unwrap();

    let report = quotes::verify_quotes(tmp.path(), None).unwrap();
    assert_eq!(report.quotes_checked, 2);
    assert_eq!(report.mismatches.len(), 1);
    assert!(report.mismatches[0].quote_preview.contains("made up"));
    assert_eq!(report.avoid_hits.len(), 1);
    assert_eq!(report.avoid_hits[0].term, "Project Chimera");
}

#[test]
fn walk_check_flags_failed_review_gate() {
    let tmp = tempdir().unwrap();
    layout::apply_scaffold(tmp.path(), layout::LayoutKind::Workflow, "Weekly").unwrap();

    fs::write(
        tmp.path().join("Steps/01-gather/REVIEW.md"),
        "Status: fail — missing Q4 numbers\n",
    )
    .unwrap();

    let report = walk::check_project(tmp.path()).unwrap();
    assert!(report.has_errors());
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.message.contains("review gate failed"))
    );
}

#[test]
fn check_warns_on_long_routing_and_large_inputs_without_approving_pending_work() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    layout::apply_scaffold(root, layout::LayoutKind::Workflow, "Demo").unwrap();
    fs::write(root.join("README.md"), "line\n".repeat(61)).unwrap();
    fs::write(root.join("Reference/README.md"), "x".repeat(32_000)).unwrap();
    let report = walk::check_project(root).unwrap();
    assert!(!report.has_errors());
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.message.contains("61 lines"))
    );
    assert!(
        report
            .steps
            .iter()
            .all(|s| s.review_state == "pending" && s.estimated_tokens > 8_000)
    );
    assert_eq!(
        report
            .findings
            .iter()
            .filter(|f| f.message.contains("context load"))
            .count(),
        2
    );
}

#[test]
fn checks_stay_in_project_and_index_keeps_owner_content() {
    let tmp = tempdir().unwrap();
    let project = tmp.path().join("project");
    fs::create_dir(&project).unwrap();
    fs::write(tmp.path().join("outside.md"), "Exact").unwrap();
    fs::write(
        project.join("README.md"),
        "> \"Exact\" [Source](../outside.md)\n",
    )
    .unwrap();
    assert_eq!(links::check_links(&project).unwrap().broken.len(), 1);
    assert_eq!(
        quotes::verify_quotes(&project, None)
            .unwrap()
            .mismatches
            .len(),
        1
    );
    let index = project.join("INDEX.md");
    fs::write(&index, "Owner index").unwrap();
    assert!(index::write_index(&project).is_err());
    assert_eq!(fs::read_to_string(index).unwrap(), "Owner index");
}

#[test]
fn audit_reports_inbound_referrers_and_rename_case_collisions() {
    let tmp = tempdir().unwrap();
    layout::apply_scaffold(tmp.path(), layout::LayoutKind::Workflow, "Migrate").unwrap();

    let audit = layout::audit_tree(tmp.path()).unwrap();
    let blueprint_entry = audit
        .files
        .iter()
        .find(|f| f.rel_path == "BLUEPRINT.md")
        .expect("BLUEPRINT.md in audit");
    assert_eq!(blueprint_entry.role, layout::FileRole::Routing);
    assert!(
        blueprint_entry
            .referenced_by
            .contains(&"README.md".to_string())
    );

    let collisions =
        layout::find_rename_collisions(tmp.path(), &["readme.md", "Steps/New.md", "steps/new.md"])
            .unwrap();
    assert_eq!(collisions.len(), 2);
}
