/// Damped harmonic oscillator for smooth Apple-like spring animations.
#[derive(Debug, Clone)]
pub struct Spring {
    pub value: f64,
    pub target: f64,
    pub velocity: f64,
}

impl Spring {
    pub fn new(initial: f64) -> Self {
        Self {
            value: initial,
            target: initial,
            velocity: 0.0,
        }
    }

    pub fn set_target(&mut self, target: f64) {
        self.target = target;
    }

    /// Advances the spring by `dt` seconds. Returns `true` if still moving.
    pub fn step(&mut self, dt: f64, stiffness: f64, damping: f64) -> bool {
        let dt = dt.min(0.05);
        let displacement = self.value - self.target;
        let force = -stiffness * displacement - damping * self.velocity;
        self.velocity += force * dt;
        self.value += self.velocity * dt;

        if displacement.abs() < 0.25 && self.velocity.abs() < 0.5 {
            self.value = self.target;
            self.velocity = 0.0;
            false
        } else {
            true
        }
    }
}
