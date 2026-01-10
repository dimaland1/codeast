use axum::{
    extract::Json,
    http::StatusCode,
    response::IntoResponse,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::analyzer::{analyze, AnalyzeConfig};
use crate::parser;
use crate::symbols::{self, FileSymbols};
use crate::complexity::{self, FileComplexity};

#[derive(Debug, Deserialize)]
pub struct AnalyzeRequest {
    pub path: String,
    #[serde(default)]
    pub symbols: bool,
    #[serde(default = "default_true")]
    pub detect_cycles: bool,
    #[serde(default)]
    pub metrics: bool,
    #[serde(default)]
    pub calls: bool,
    #[serde(default)]
    pub duplicates: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Serialize)]
pub struct ErrorResponse {
    pub error: String,
}

#[derive(Debug, Serialize)]
pub struct HealthResponse {
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct AnalyzeFileRequest {
    pub file: String,
    #[serde(default)]
    pub symbols: bool,
    #[serde(default)]
    pub metrics: bool,
    #[serde(default)]
    pub calls: bool,
}

#[derive(Debug, Serialize)]
pub struct FileImport {
    pub source: String,
    pub is_external: bool,
    pub line: usize,
}

#[derive(Debug, Serialize)]
pub struct AnalyzeFileResponse {
    pub file: String,
    pub imports: Vec<FileImport>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub symbols: Option<FileSymbols>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub complexity: Option<FileComplexity>,
}

/// POST /analyze - Analyze a codebase
pub async fn analyze_handler(
    Json(request): Json<AnalyzeRequest>,
) -> impl IntoResponse {
    // Security: Reject absolute paths - DISABLED for local usage
    let path = PathBuf::from(&request.path);
    /*
    if path.is_absolute() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "error": "Absolute paths are not allowed for security reasons. Use relative paths only."
            })),
        );
    }
    */

    // Security: Reject path traversal attempts
    if request.path.contains("..") {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "error": "Path traversal is not allowed for security reasons."
            })),
        );
    }

    // Check if path exists
    if !path.exists() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "error": format!("Path does not exist: {}", request.path)
            })),
        );
    }

    // Check if path is a directory
    if !path.is_dir() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "error": format!("Path is not a directory: {}", request.path)
            })),
        );
    }

    // Run analysis
    let config = AnalyzeConfig::new(path)
        .with_symbols(request.symbols)
        .with_cycles(request.detect_cycles)
        .with_metrics(request.metrics)
        .with_calls(request.calls)
        .with_duplicates(request.duplicates);

    match analyze(config) {
        Ok(result) => (
            StatusCode::OK,
            Json(serde_json::to_value(&result.graph_json).unwrap_or_default()),
        ),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({
                "error": format!("Analysis failed: {}", e)
            })),
        ),
    }
}

/// GET /health - Health check endpoint
pub async fn health_handler() -> impl IntoResponse {
    Json(HealthResponse {
        status: "ok".to_string(),
    })
}

/// POST /analyze-file - Analyze a single file (fast)
pub async fn analyze_file_handler(
    Json(request): Json<AnalyzeFileRequest>,
) -> impl IntoResponse {
    let path = PathBuf::from(&request.file);

    // Check if file exists
    if !path.exists() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "error": format!("File does not exist: {}", request.file)
            })),
        );
    }

    // Check if path is a file
    if !path.is_file() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "error": format!("Path is not a file: {}", request.file)
            })),
        );
    }

    // Extract imports
    let imports = match parser::extract_imports(&path) {
        Ok(imports) => imports
            .into_iter()
            .map(|i| FileImport {
                source: i.source,
                is_external: i.is_external,
                line: i.line,
            })
            .collect(),
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({
                    "error": format!("Failed to parse imports: {}", e)
                })),
            );
        }
    };

    // Extract symbols if requested
    let symbols = if request.symbols || request.calls {
        let result = if request.calls {
            symbols::extract_symbols_with_calls(&path)
        } else {
            symbols::extract_symbols(&path)
        };
        match result {
            Ok(s) => Some(s),
            Err(_) => None,
        }
    } else {
        None
    };

    // Calculate complexity if requested
    let complexity = if request.metrics {
        match complexity::calculate_complexity(&path) {
            Ok(c) => Some(c),
            Err(_) => None,
        }
    } else {
        None
    };

    let response = AnalyzeFileResponse {
        file: request.file,
        imports,
        symbols,
        complexity,
    };

    (
        StatusCode::OK,
        Json(serde_json::to_value(&response).unwrap_or_default()),
    )
}
