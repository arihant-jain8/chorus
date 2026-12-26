pub trait Sink {
    fn name(&self) -> &str;
    fn set_volume(&self, volume: f32);
    fn get_volume(&self) -> f32;
    fn set_mute(&self, muted: bool);
    fn is_dead(&self) -> bool;
    fn is_hardware(&self) -> bool {
        true
    }
}
