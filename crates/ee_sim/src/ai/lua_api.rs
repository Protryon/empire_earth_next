//! Simulation-specific context layered on a borrowed VM stack.
pub(crate) use ee_lua::*;

#[derive(Clone, Copy)]
pub(crate) struct LuaCtx<'a>(Context<'a>, Option<&'a super::lua_host::VmBinding>);

impl<'a> std::ops::Deref for LuaCtx<'a> {
    type Target = Context<'a>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl<'a> LuaCtx<'a> {
    pub(crate) fn new(ctx: Context<'a>) -> Self {
        Self(ctx, None)
    }
    pub(super) fn bind(self, binding: &'a super::lua_host::VmBinding) -> Self {
        Self(self.0, Some(binding))
    }

    #[cfg(not(test))]
    pub(super) fn standalone(self) -> bool {
        matches!(self.1, Some((_, super::lua_host::BindingOwner::Standalone(_))))
    }

    pub(super) fn owner(self) -> &'a dyn crate::world::game_hooks::GameWorld {
        self.1.expect("unit binding requires gameplay").1.owner()
    }

    pub(super) fn token(self) -> &'a crate::world::WorldRead<'static> {
        &self.1.expect("unit binding requires gameplay").0
    }

    #[inline(always)]
    pub(crate) fn charge(self, amount: i64) {
        crate::ai::lua_host::charge(self, amount)
    }

    #[inline(always)]
    pub(crate) fn used_binding(self) -> i32 {
        crate::ai::lua_host::used_binding(self)
    }
}
