# Claude Code Integration

Install all 19 AQK skills into a target project's `.claude/skills/` directory, or once globally into `~/.claude/skills/`:

```bash
aqk install --agent claude
aqk install --agent claude --global
```

All skills are prefixed with `aqk-` to prevent collisions with existing global or repository skills.
