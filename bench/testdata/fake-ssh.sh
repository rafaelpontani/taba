#!/usr/bin/env bash
# A stand-in for ssh in bench/remote.test.mjs: drops the options and the host and runs the command on this machine,
# with FAKE_SSH_HOME as the home folder of the "host".
while [ $# -gt 0 ] && [ "${1#-}" != "$1" ]; do shift; done
shift
cd "$FAKE_SSH_HOME"
HOME="$FAKE_SSH_HOME" exec bash -c "$*"
