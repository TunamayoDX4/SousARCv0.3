// These measurement and manual verification commands run outside the test reporters.
export {}
function fail() {
  process.stderr.write('test.command.failure\n')
  process.exit(1)
}

process.on('uncaughtException', fail)
process.on('unhandledRejection', fail)
