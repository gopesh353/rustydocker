//! GPUI actions.
//!
//! Actions are the internal vocabulary for UI callbacks. The visible interface
//! calls methods directly from labelled buttons; these handlers remain
//! available for programmatic use. No key bindings are registered, so the app
//! is fully usable with the mouse.

gpui::actions!(
    rustydocker,
    [
        // navigation
        NextPanel,
        PrevPanel,
        FocusPanel1,
        FocusPanel2,
        FocusPanel3,
        FocusPanel4,
        FocusPanel5,
        // lists
        MoveDown,
        MoveUp,
        JumpTop,
        JumpBottom,
        ClearSelection,
        FocusFilter,
        // detail
        TabLogs,
        TabStats,
        TabInspect,
        // per-panel actions
        StartStop,
        Restart,
        PauseUnpause,
        Delete,
        ExecShell,
        OpenBrowser,
        Attach,
        PrunePanel,
        Inspect,
        ComposeUp,
        ComposeDown,
        ComposeRestart,
        ComposeLogs,
        // global
        ToggleHelp,
        OpenConfig,
        ToggleBulk,
        ToggleCustom,
        ToggleTheme,
        ScreenModeNext,
        ScreenModePrev,
        Quit,
        RefreshAll,
    ]
);
