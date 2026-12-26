//! Десктопная точка входа Ferrum Machina. На Android используется `android_main` в `src/lib.rs` (cdylib).

fn main() -> anyhow::Result<()> {
    ferrum_machina::run()
}
