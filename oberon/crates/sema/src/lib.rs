//! Name resolution, the type algebra, and the constant folder support the
//! checks in DESIGN 7-8. This phase consumes the syntax AST and produces a
//! checked module plus its diagnostics. It never reads the source text again.

pub mod const_eval;
pub mod resolve;
pub mod sema;
pub mod sym;
pub mod types;

pub use syntax::diag::{dedup_diagnostics, Diagnostic, Severity};

use syntax::ast::Module;
use syntax::diag::parse_with_diagnostics_dialect;
use syntax::{parse_module, Dialect, ParseErr};
use sym::Interface;

/// Parse *and* check a module, reporting syntax errors and semantic errors in
/// one run: the grammar recovers at statement level, so a file with three bad
/// statements is still type-checked.
pub fn check_module_recovering(
    input: &str,
    interfaces: &[Interface],
) -> (Option<Module>, Vec<Diagnostic>) {
    check_module_recovering_dialect(input, interfaces, Dialect::Report)
}

pub fn check_module_recovering_dialect(
    input: &str,
    interfaces: &[Interface],
    dialect: Dialect,
) -> (Option<Module>, Vec<Diagnostic>) {
    let (module, diags) = parse_with_diagnostics_dialect(input, dialect);
    check_parsed_module(module, diags, interfaces)
}

/// Check the same parsed module while retaining the lexer's source line index.
pub fn check_module_recovering_with_lines(
    input: &str,
    interfaces: &[Interface],
) -> (Option<Module>, Vec<Diagnostic>, syntax::lexer::SourceLines) {
    let (module, diagnostics, lines) = syntax::diag::parse_with_diagnostics_and_lines(input);
    let (module, diagnostics) = check_parsed_module(module, diagnostics, interfaces);
    (module, diagnostics, lines)
}

/// Check an already-parsed module, retaining any diagnostics the parse
/// already produced, so consumers need not parse the same source twice.
pub fn check_parsed_module(
    module: Option<Module>,
    mut diags: Vec<Diagnostic>,
    interfaces: &[Interface],
) -> (Option<Module>, Vec<Diagnostic>) {
    match module {
        Some(mut m) => {
            let (_, mut sem) = sema::Sema::check(&mut m, interfaces);
            diags.append(&mut sem);
            dedup_diagnostics(&mut diags);
            diags.sort_by_key(|d| (d.span.lo, d.span.hi));
            (Some(m), diags)
        }
        None => (None, diags),
    }
}

/// Parse a module and run the semantic pass over it (DESIGN 7-8). The module
pub fn check_module<'input>(
    input: &'input str,
    interfaces: &[Interface],
) -> Result<(Module, Vec<Diagnostic>), ParseErr<'input>> {
    let mut m = parse_module(input)?;
    let (_, diags) = sema::Sema::check(&mut m, interfaces);
    Ok((m, diags))
}
