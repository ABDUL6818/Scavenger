import { describe, it, expect } from 'vitest'
import { readFileSync, readdirSync, existsSync } from 'fs'
import ts from 'typescript'
import path from 'path'

describe('Admin Components Audit', () => {
  const adminComponentsDir = path.join(__dirname, './components/admin')
  const srcDir = path.join(__dirname, '.')

  function isComponentFile(filename: string): boolean {
    return (
      filename.endsWith('.tsx') &&
      !filename.endsWith('.test.tsx') &&
      /^[A-Z]/.test(filename)
    )
  }

  const tabs = readdirSync(adminComponentsDir)
    .filter(isComponentFile)
    .map((file) => path.basename(file, '.tsx'))
    .sort()

  function parseSource(file: string) {
    return ts.createSourceFile(file, readFileSync(file, 'utf8'), ts.ScriptTarget.Latest)
  }

  it('exports every admin tab and no orphaned tabs from the public entry point', () => {
    const entry = parseSource(path.join(adminComponentsDir, 'index.ts'))
    const exports = entry.statements.flatMap((statement) => {
      if (!ts.isExportDeclaration(statement) || statement.isTypeOnly) return []
      const clause = statement.exportClause
      if (!clause || !ts.isNamedExports(clause)) return []
      return clause.elements
        .filter((item) => !item.isTypeOnly && item.name.text.endsWith('Tab'))
        .map((item) => item.name.text)
    })

    expect(tabs.length).toBeGreaterThan(0)
    expect(exports.sort()).toEqual(tabs)
  })

  it('renders each tab through a dashboard import, including aliased imports', () => {
    const page = parseSource(path.join(srcDir, 'pages/AdminDashboardPage.tsx'))
    const rendered = new Set<string>()
    function visit(node: ts.Node) {
      if (ts.isJsxOpeningElement(node) || ts.isJsxSelfClosingElement(node)) {
        rendered.add(node.tagName.getText(page))
      }
      ts.forEachChild(node, visit)
    }
    visit(page)

    const used = new Set<string>()
    for (const statement of page.statements) {
      if (!ts.isImportDeclaration(statement) || !ts.isStringLiteral(statement.moduleSpecifier)) continue
      if (statement.moduleSpecifier.text !== '@/components/admin') continue
      const clause = statement.importClause
      const bindings = clause?.namedBindings
      if (clause?.isTypeOnly || !bindings || !ts.isNamedImports(bindings)) continue
      for (const item of bindings.elements) {
        if (!item.isTypeOnly && rendered.has(item.name.text)) {
          used.add((item.propertyName ?? item.name).text)
        }
      }
    }

    expect(tabs.filter((tab) => !used.has(tab))).toEqual([])
  })

  describe('admin components have tests', () => {
    it('should have test files for admin components', () => {
      const testFiles = readdirSync(adminComponentsDir).filter((f) => f.endsWith('.test.tsx'))
      expect(testFiles.length).toBeGreaterThan(0)
    })

    it('should have AdminTabs test file', () => {
      const testPath = path.join(adminComponentsDir, 'AdminTabs.test.tsx')
      expect(existsSync(testPath)).toBe(true)
    })
  })

  describe('admin components follow naming convention', () => {
    it('should name components with Tab suffix for tab components', () => {
      if (existsSync(adminComponentsDir)) {
        const files = readdirSync(adminComponentsDir)
        const tabComponents = files.filter((f) => f.endsWith('Tab.tsx'))
        expect(tabComponents.length).toBeGreaterThan(0)
      }
    })

    it('should maintain consistent file naming', () => {
      if (existsSync(adminComponentsDir)) {
        const files = readdirSync(adminComponentsDir)
        const componentFiles = files.filter(isComponentFile)

        componentFiles.forEach((file) => {
          expect(file).toMatch(/^[A-Z][a-zA-Z0-9]*\.tsx$/)
        })
      }
    })
  })
})
