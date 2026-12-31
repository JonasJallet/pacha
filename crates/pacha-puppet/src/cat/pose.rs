use super::curve::smooth;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Trait {
    Body,
    Head,
    Tail,
    Tongue,
    Face,
    Ear,
    Paw,
}

impl Trait {
    pub(super) const fn lead(self) -> f64 {
        match self {
            Trait::Head => 0.045,
            Trait::Tail => -0.09,
            Trait::Ear => -0.03,
            Trait::Body | Trait::Tongue | Trait::Face | Trait::Paw => 0.0,
        }
    }

    pub(super) const fn stiffness(self) -> f64 {
        match self {
            Trait::Tail | Trait::Tongue => 7.0,
            Trait::Body => 10.0,
            Trait::Head => 11.0,
            Trait::Paw => 13.0,
            Trait::Ear => 14.0,
            Trait::Face => 17.0,
        }
    }
}

macro_rules! traits {
    ($($name:ident: $kind:ident = $sitting:expr,)*) => {
        #[derive(Debug, Clone, Copy, PartialEq)]
        pub(super) struct Pose {
            $(pub(super) $name: f64,)*
        }

        pub(super) const TRAITS: &[Trait] = &[$(Trait::$kind,)*];
        pub(super) const COUNT: usize = TRAITS.len();
        pub(super) type Values = [f64; COUNT];

        impl Pose {
            pub(super) const fn values(&self) -> Values {
                [$(self.$name,)*]
            }

            pub(super) const fn from_values([$($name,)*]: Values) -> Pose {
                Pose { $($name,)* }
            }
        }

        pub(super) const SIT: Pose = Pose { $($name: $sitting,)* };
    };
}

traits! {
    lift: Body = 0.0,
    heading: Body = 0.36,
    squash: Body = 1.0,
    pitch: Body = 0.0,
    ahead: Body = 0.0,
    hip_f: Body = -36.0,
    hip_y: Body = 57.0,
    hip_r: Body = 53.0,
    mid_f: Body = -22.0,
    mid_y: Body = 90.0,
    mid_r: Body = 49.0,
    chest_f: Body = -3.0,
    chest_y: Body = 124.0,
    chest_r: Body = 41.0,
    head_f: Head = 18.0,
    head_y: Head = 207.0,
    head_s: Head = 0.0,
    tilt: Head = 0.0,
    turn: Head = 0.2,
    nod: Head = 0.0,
    skull: Head = 1.0,
    eyes: Face = 1.0,
    lids: Face = -1.0,
    pupils: Face = 1.0,
    slant: Face = 0.0,
    look_x: Head = 0.0,
    look_y: Head = 0.0,
    mouth: Face = 0.0,
    pout: Face = 0.0,
    tongue: Tongue = 0.0,
    ear_l: Ear = 0.0,
    ear_r: Ear = 0.0,
    elbow: Body = 0.0,
    near_fore_f: Paw = 21.0,
    near_fore_y: Paw = 15.0,
    near_fore_s: Paw = 15.0,
    near_fore_a: Paw = 0.0,
    far_fore_f: Paw = 29.0,
    far_fore_y: Paw = 15.0,
    far_fore_s: Paw = -15.0,
    far_fore_a: Paw = 0.0,
    near_hind_f: Paw = 2.0,
    near_hind_y: Paw = 15.0,
    near_hind_s: Paw = 27.0,
    near_hind_a: Paw = 0.0,
    far_hind_f: Paw = 8.0,
    far_hind_y: Paw = 15.0,
    far_hind_s: Paw = -25.0,
    far_hind_a: Paw = 0.0,
    tail_f: Tail = -44.0,
    tail_y: Tail = -37.0,
    tail_root: Tail = -4.0,
    tail_bend: Tail = 42.0,
    tail_curl: Tail = 178.0,
    tail_side: Tail = 0.0,
    tail_wrap: Tail = 0.0,
    tail_length: Tail = 1.0,
    tail_sway: Tail = 1.0,
    belly: Body = -1.0,
    haunch: Body = 35.0,
    sway: Body = 0.0,
    near_pad: Body = 0.0,
    far_pad: Body = 0.0,
    glass: Head = 0.0,
    near_big: Body = 0.0,
    far_big: Body = 0.0,
}

macro_rules! pose {
    ($base:ident, $($name:ident: $value:expr),+ $(,)?) => {
        $crate::cat::pose::Pose { $($name: $value,)+ ..$base }
    };
}

pub(super) use pose;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Paw {
    NearFore,
    FarFore,
    NearHind,
    FarHind,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Foot {
    pub(super) f: f64,
    pub(super) y: f64,
    pub(super) s: f64,
    pub(super) angle: f64,
}

impl Paw {
    pub(super) const ALL: [Paw; 4] = [Paw::NearFore, Paw::FarFore, Paw::NearHind, Paw::FarHind];

    pub(super) const fn is_near(self) -> bool {
        matches!(self, Paw::NearFore | Paw::NearHind)
    }

    pub(super) const fn is_fore(self) -> bool {
        matches!(self, Paw::NearFore | Paw::FarFore)
    }
}

pub(super) const fn swapped<T: Copy>([near_fore, far_fore, near_hind, far_hind]: [T; 4]) -> [T; 4] {
    [far_fore, near_fore, far_hind, near_hind]
}

impl Pose {
    pub(super) fn mirrored(mut self) -> Pose {
        let feet = swapped(Paw::ALL.map(|paw| self.foot(paw)));
        for (paw, foot) in Paw::ALL.into_iter().zip(feet) {
            self.set_foot(paw, Foot { s: -foot.s, ..foot });
        }
        Pose {
            sway: -self.sway,
            head_s: -self.head_s,
            tail_side: -self.tail_side,
            tail_wrap: -self.tail_wrap,
            near_pad: self.far_pad,
            far_pad: self.near_pad,
            near_big: self.far_big,
            far_big: self.near_big,
            ..self
        }
    }

    pub(super) fn elbow_at(&self, height: f64) -> f64 {
        self.elbow * smooth(85.0, 135.0, height)
    }

    pub(super) const fn foot(&self, paw: Paw) -> Foot {
        let (f, y, s, angle) = match paw {
            Paw::NearFore => (
                self.near_fore_f,
                self.near_fore_y,
                self.near_fore_s,
                self.near_fore_a,
            ),
            Paw::FarFore => (
                self.far_fore_f,
                self.far_fore_y,
                self.far_fore_s,
                self.far_fore_a,
            ),
            Paw::NearHind => (
                self.near_hind_f,
                self.near_hind_y,
                self.near_hind_s,
                self.near_hind_a,
            ),
            Paw::FarHind => (
                self.far_hind_f,
                self.far_hind_y,
                self.far_hind_s,
                self.far_hind_a,
            ),
        };
        Foot { f, y, s, angle }
    }

    pub(super) const fn set_foot(&mut self, paw: Paw, foot: Foot) {
        let Foot { f, y, s, angle } = foot;
        match paw {
            Paw::NearFore => {
                self.near_fore_f = f;
                self.near_fore_y = y;
                self.near_fore_s = s;
                self.near_fore_a = angle;
            }
            Paw::FarFore => {
                self.far_fore_f = f;
                self.far_fore_y = y;
                self.far_fore_s = s;
                self.far_fore_a = angle;
            }
            Paw::NearHind => {
                self.near_hind_f = f;
                self.near_hind_y = y;
                self.near_hind_s = s;
                self.near_hind_a = angle;
            }
            Paw::FarHind => {
                self.far_hind_f = f;
                self.far_hind_y = y;
                self.far_hind_s = s;
                self.far_hind_a = angle;
            }
        }
    }
}
