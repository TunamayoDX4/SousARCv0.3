// Test names, assertion diffs, stack traces and worker streams may contain fixtures.
export default async function* report(events) {
  let index = 0
  for await (const event of events) {
    if (event.type === 'test:pass' || event.type === 'test:fail') {
      index++
      if (event.type === 'test:fail') yield 'test.failure ' + index + '\n'
    }
    if (event.type === 'test:summary' && !event.data.file) {
      const { passed, failed, skipped, cancelled } = event.data.counts
      yield `test.summary passed=${passed} failed=${failed} skipped=${skipped} cancelled=${cancelled}\n`
    }
  }
}
