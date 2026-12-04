/// The Knight version to support
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)] // todo: ords?
#[cfg_attr(feature = "clap", derive(clap::ValueEnum))]
pub enum Version {
	#[cfg_attr(feature = "clap", value(name = "3.1.0"))]
	#[default]
	V3_1_0,

	#[cfg_attr(feature = "clap", value(name = "2.0.1"))]
	V2_0_1,
}
