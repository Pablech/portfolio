//! Embedded résumé PDF.

/// Résumé bytes, embedded from `static/resume.pdf` at build time.
///
/// Updating the curriculum means replacing the PDF and rebuilding — the
/// binary is frozen at compile time, consistent with the site's other
/// static content.
pub const RESUME_PDF_BYTES: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/static/resume.pdf"));