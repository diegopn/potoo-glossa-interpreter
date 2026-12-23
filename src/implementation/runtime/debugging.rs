use super::*;

impl Machine<'_> {
    pub(super) fn debug_variables(&self) -> Vec<DebugVariable> {
        let mut variables = self
            .cells
            .iter()
            .map(|(name, cell)| DebugVariable {
                name: name.clone(),
                dimensions: cell.dimensions.clone(),
                values: cell.values.iter().take(64).cloned().collect(),
            })
            .collect::<Vec<_>>();
        for (name, value) in self.global_constants.iter().chain(&self.constants) {
            variables.push(DebugVariable {
                name: name.clone(),
                dimensions: Vec::new(),
                values: vec![Some(value.clone())],
            });
        }
        variables.sort_by(|a, b| a.name.cmp(&b.name));
        variables
    }

    pub(super) fn debug_poll(&mut self, span: Span, host: &mut impl Host) -> Result<(), RunError> {
        if host.should_stop()
            || self
                .debugger
                .as_deref_mut()
                .is_some_and(|debugger| debugger.should_stop())
        {
            return Err(Self::error(span, "execution stopped"));
        }
        Ok(())
    }

    pub(super) fn debug_before(
        &mut self,
        span: Span,
        host: &mut impl Host,
    ) -> Result<(), RunError> {
        self.debug_poll(span, host)?;
        let Some(debugger) = self.debugger.as_deref_mut() else {
            return Ok(());
        };
        if !self.debug_step && !debugger.is_breakpoint(span.line) {
            return Ok(());
        }
        let variables = self.debug_variables();
        let event = DebugEvent {
            span,
            depth: self.call_depth,
            frame_name: self.debug_frame_name.clone(),
            variables,
            callers: self.debug_callers.clone(),
        };
        match self
            .debugger
            .as_deref_mut()
            .unwrap()
            .before_statement(&event)
        {
            DebugAction::Continue => self.debug_step = false,
            DebugAction::Step => self.debug_step = true,
            DebugAction::Stop => return Err(Self::error(span, "execution stopped")),
        }
        self.debug_poll(span, host)
    }
}
