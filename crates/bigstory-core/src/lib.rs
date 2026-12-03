pub mod gemini;
pub mod manifest;
pub mod types;
pub mod validator;

pub use gemini::{
    build_generate_request_body, build_system_instruction, parse_gemini_response_body,
    response_schema, GeminiClient,
};
pub use manifest::{
    AppContract, BigOsManifest, EventContract, LuaFunctionContract, DEFAULT_MANIFEST_FILENAME,
};
pub use types::{
    default_gemini_model, CritiqueSeverity, GeminiConfig, NarrativeCritique, StoryGenerationResult,
};
pub use validator::{validate_lua_syntax, validate_lua_syntax_with_manifest};
