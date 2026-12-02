# Application Discovery Procedure

## Steps

1. Start the application using the test command in `.aqk/project.yaml`.
2. Capture the initial screen (screenshot + DOM/accessibility tree if available).
3. Enumerate every top-level navigation item, menu bar entry, and toolbar action.
4. Visit each view systematically and list:
   - View title and route/identifier
   - Primary actions and modals/dialogs
   - Forms, tables, search/filter controls
   - Destructive operations (do not run against production data)
5. Check developer console / IPC logs for startup warnings or errors.
6. Propose candidate scenarios under `.aqk/scenarios/` covering the main user journeys.
