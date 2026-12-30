import type { Reporter, Suite, TestCase, TestResult } from '@playwright/test/reporter'

export default class TestReporter implements Reporter {
  private readonly indices = new Map<TestCase, number>()

  printsToStdio() { return true }

  onBegin(_: unknown, suite: Suite) {
    suite.allTests().forEach((test, index) => this.indices.set(test, index + 1))
  }

  onTestEnd(test: TestCase, result: TestResult) {
    process.stdout.write(`browser.test ${this.indices.get(test)} ${result.status}\n`)
  }

  onError() {
    process.stderr.write('browser.runner.failure\n')
  }
}
