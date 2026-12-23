pub mod files;
pub mod plugin;
pub mod waters;
pub const ID: &str = "fathoms";
flint_plugin::export!(plugin::Fathoms);
