import { describe, expect, it } from 'vitest';
import { render } from '@testing-library/react';
import { axe } from '@/test/axe';

describe('the axe helper', () => {
  it('reports a critical violation, so a passing screen means something', async () => {
    const { container } = render(<button type="button" />);
    const results = await axe(container);
    expect(results.violations.map((violation) => violation.id)).toContain('button-name');
    expect(() => expect(results).toHaveNoViolations()).toThrow();
  });

  it('reports a serious violation inside nested content', async () => {
    const { container } = render(<ol role="log"><li>Alice played Mountain</li></ol>);
    const results = await axe(container);
    expect(() => expect(results).toHaveNoViolations()).toThrow();
  });

  it('lets a moderate violation pass', async () => {
    const { container } = render(<div><h3>No landmark around this heading</h3></div>);
    expect(await axe(container)).toHaveNoViolations();
  });
});
