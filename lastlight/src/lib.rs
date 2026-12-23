pub mod blocks;
pub mod files;
pub mod plugin;
pub const ID: &str = "lastlight";
flint_plugin::export!(plugin::Lastlight);
