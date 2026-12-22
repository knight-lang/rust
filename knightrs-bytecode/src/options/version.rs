/// The Knight version to support
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)] // todo: ords?
#[cfg_attr(feature = "clap", derive(clap::ValueEnum))]
pub enum Version {
	#[cfg_attr(feature = "clap", value(name = "4.0.0a"))]
	#[default]
	V4_0_0a,

	#[cfg_attr(feature = "clap", value(name = "3.1.0"))]
	V3_1_0,

	#[cfg_attr(feature = "clap", value(name = "2.0.1"))]
	V2_0_1,
}
