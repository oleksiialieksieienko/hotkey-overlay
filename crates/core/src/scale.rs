//! How many physical pixels a monitor has per logical pixel.

/// The scale of a monitor, kept exactly: in 96ths, as Windows counts it in
/// dots per inch, where 96 is 100 %.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Scale(u32);

impl Scale {
    const ONE: u32 = 96;

    /// `n` physical pixels per logical one; 0 counts as 1.
    pub fn whole(n: u32) -> Self {
        Self(n.max(1) * Self::ONE)
    }

    /// The scale Windows gives as `dpi`: 144 is 150 %. Less than 96 counts as 96.
    pub fn from_dpi(dpi: u32) -> Self {
        Self(dpi.max(Self::ONE))
    }

    /// Physical pixels per logical pixel.
    pub fn factor(self) -> f32 {
        self.0 as f32 / Self::ONE as f32
    }

    /// The physical pixel in which the logical position `at` falls.
    pub fn physical_position(self, at: u32) -> u32 {
        at * self.0 / Self::ONE
    }

    /// The physical pixels that cover `length` logical ones.
    pub fn physical_length(self, length: u32) -> u32 {
        (length * self.0).div_ceil(Self::ONE)
    }

    /// The logical position of the physical one, rounded down.
    pub fn logical_floor(self, physical: i32) -> i32 {
        (physical * Self::ONE as i32).div_euclid(self.0 as i32)
    }

    /// The logical position of the physical one, rounded up.
    pub fn logical_ceil(self, physical: i32) -> i32 {
        -self.logical_floor(-physical)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_whole_scale_multiplies() {
        let scale = Scale::whole(2);
        assert_eq!(scale, Scale::from_dpi(192));
        assert_eq!(scale.factor(), 2.0);
        assert_eq!(scale.physical_position(7), 14);
        assert_eq!(scale.physical_length(7), 14);
        assert_eq!((scale.logical_floor(14), scale.logical_ceil(14)), (7, 7));
    }

    #[test]
    fn a_fractional_scale_is_not_rounded_to_a_whole_one() {
        let scale = Scale::from_dpi(120);
        assert_eq!(scale.factor(), 1.25);
        assert_eq!(scale.physical_position(1536), 1920);
        assert_eq!(scale.logical_floor(1920), 1536);
    }

    #[test]
    fn logical_positions_round_the_way_asked_on_both_sides_of_zero() {
        let scale = Scale::from_dpi(144);
        assert_eq!(
            (scale.logical_floor(100), scale.logical_ceil(100)),
            (66, 67)
        );
        assert_eq!(
            (scale.logical_floor(-100), scale.logical_ceil(-100)),
            (-67, -66)
        );
    }

    /// Otherwise the buffer would stick out over the next monitor.
    #[test]
    fn a_rect_inside_the_monitor_stays_inside_in_physical_pixels() {
        for dpi in [96, 110, 120, 144, 168, 192] {
            let scale = Scale::from_dpi(dpi);
            let width = scale.logical_floor(1920) as u32;
            for x in 0..width {
                let right = scale.physical_position(x) + scale.physical_length(width - x);
                assert!(right <= 1920, "{dpi} dpi, x = {x}: {right}");
            }
        }
    }
}
