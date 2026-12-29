use lab_platform::{Platform, Result};
pub fn init(p: &mut Platform) -> Result<()> {
    p.declare(lab_interface::LABEL, "show platform")
}
