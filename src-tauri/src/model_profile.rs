//! Programmer model profile: the catalog section, ZIF socket, and qualification
//! status that follow from the programmer model the hardware reports.

use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};

use minipro_core::{
    device::{Device, ProgrammerModel},
    operations,
    zif::{ZifSpec, zif_spec},
};

/// The catalog and socket shown until a programmer reports its model.
const DEFAULT_MODEL: ProgrammerModel = ProgrammerModel::T48;

/// The only model on which the bundled chip and SRAM profiles were validated.
/// Every chip operation stays disabled on other models.
const QUALIFIED_MODEL: ProgrammerModel = ProgrammerModel::T48;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModelProfile {
    model: ProgrammerModel,
}

impl Default for ModelProfile {
    fn default() -> Self {
        Self::new(DEFAULT_MODEL)
    }
}

impl ModelProfile {
    pub const fn new(model: ProgrammerModel) -> Self {
        Self { model }
    }

    /// The profile that the bundled chip and SRAM profiles were validated on.
    pub const fn qualified() -> Self {
        Self::new(QUALIFIED_MODEL)
    }

    pub fn model(self) -> ProgrammerModel {
        self.model
    }

    pub fn zif(self) -> ZifSpec {
        zif_spec(self.model)
    }

    pub fn socket_pins(self) -> usize {
        self.zif().pins
    }

    /// Whether this model runs a pin contact check before writing to the chip.
    pub fn pin_check_gate_applies(self, chip: &Device) -> bool {
        operations::pin_check_gate_applies(self.model, false, chip)
    }

    /// Whether the bundled chip and SRAM profiles may run on this model.
    pub fn runs_qualified_profiles(self) -> bool {
        self.model == QUALIFIED_MODEL
    }
}

/// The model reported by the latest connection check. It is empty while no
/// programmer is connected, and the default profile applies.
#[derive(Clone, Default)]
pub struct ConnectedModel(Arc<AtomicU8>);

impl ConnectedModel {
    pub fn set(&self, model: Option<ProgrammerModel>) {
        self.0
            .store(model.map_or(0, |model| model as u8), Ordering::Release);
    }

    pub fn profile(&self) -> ModelProfile {
        ProgrammerModel::try_from(self.0.load(Ordering::Acquire))
            .map_or_else(|_| ModelProfile::default(), ModelProfile::new)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_MODELS: [ProgrammerModel; 6] = [
        ProgrammerModel::Tl866a,
        ProgrammerModel::Tl866cs,
        ProgrammerModel::Tl866iiPlus,
        ProgrammerModel::T56,
        ProgrammerModel::T48,
        ProgrammerModel::T76,
    ];

    #[test]
    fn default_profile_is_the_t48() {
        let profile = ModelProfile::default();
        assert_eq!(profile.model(), ProgrammerModel::T48);
        assert_eq!(profile.socket_pins(), 40);
        assert!(profile.runs_qualified_profiles());
        assert_eq!(ModelProfile::qualified(), profile);
    }

    #[test]
    fn only_the_t48_runs_the_qualified_profiles() {
        for model in ALL_MODELS {
            assert_eq!(
                ModelProfile::new(model).runs_qualified_profiles(),
                model == ProgrammerModel::T48,
                "{model}"
            );
        }
    }

    #[test]
    fn socket_size_follows_the_model() {
        assert_eq!(
            ModelProfile::new(ProgrammerModel::Tl866iiPlus).socket_pins(),
            40
        );
        assert_eq!(ModelProfile::new(ProgrammerModel::T56).socket_pins(), 48);
        assert_eq!(ModelProfile::new(ProgrammerModel::T76).socket_pins(), 48);
    }

    #[test]
    fn connected_model_falls_back_to_the_default_profile() {
        let connected = ConnectedModel::default();
        assert_eq!(connected.profile(), ModelProfile::default());
        for model in ALL_MODELS {
            connected.set(Some(model));
            assert_eq!(connected.profile().model(), model);
        }
        connected.set(None);
        assert_eq!(connected.profile(), ModelProfile::default());
    }
}
