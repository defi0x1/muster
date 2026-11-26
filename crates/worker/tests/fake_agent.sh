#!/bin/sh
# Records the environment exactly as the worker passed it (the python3 shim on macOS adds its
# own variables), then runs the fake agent in the same process.
env > "${TMPDIR:-/tmp}/muster-fake-env-$$"
exec python3 "$(dirname "$0")/fake_agent.py" "$@"
