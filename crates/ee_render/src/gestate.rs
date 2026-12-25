//! What a draw's states can be: the blending's factors, the comparisons of the depth and alpha tests, the culling and
//! the use of the depth buffer.

/// What the drawn colour (source) or the one behind it (destination) is multiplied by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlendFactor {
    Zero,
    One,
    SrcAlpha,
    InvSrcAlpha,
    InvDestAlpha,
    DestColor,
}

/// When a depth or an alpha passes its test against the one behind it or the reference.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CompareFunction {
    Never,
    Less,
    LessEqual,
    Equal,
    NotEqual,
    GreaterEqual,
    Greater,
    Always,
}

/// Which triangles are left out, by the turn of their corners on the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CullMode {
    #[default]
    None,
    /// the clockwise ones
    Cw,
    /// the counter-clockwise ones
    Ccw,
}

/// What a draw does with the depth buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZBufferMode {
    Disabled,
    /// It writes its depth, and is tested as well: there is no writing without the test.
    WriteOnly,
    TestOnly,
    TestAndWrite,
}
