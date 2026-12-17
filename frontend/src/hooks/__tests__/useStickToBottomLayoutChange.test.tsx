import { afterEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/react';
import { useStickToBottom } from '../useStickToBottom';

const LIST_HEIGHT = 100;
let contentHeight = 300;

class FakeResizeObserver {
  observe() {}
  disconnect() {}
}

function List({ lines }: { lines: number }) {
  const { ref, onScroll } = useStickToBottom<HTMLDivElement>(lines);
  return (
    <div ref={ref} onScroll={onScroll} data-testid="list">
      <ol>{Array.from({ length: lines }, (_, index) => <li key={index}>line {index}</li>)}</ol>
    </div>
  );
}

function fakeLayout(element: HTMLElement) {
  Object.defineProperty(element, 'scrollHeight', { configurable: true, get: () => contentHeight });
  Object.defineProperty(element, 'clientHeight', { configurable: true, get: () => LIST_HEIGHT });
}

describe('useStickToBottom across a layout change', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    contentHeight = 300;
  });

  it('stays on the newest line when the browser moves the list up as its lines rewrap', () => {
    vi.stubGlobal('ResizeObserver', FakeResizeObserver);
    const { rerender } = render(<List lines={3} />);
    const list = screen.getByTestId('list');
    fakeLayout(list);
    list.scrollTop = 200;
    fireEvent.scroll(list);

    contentHeight = 500;
    list.scrollTop = 150;
    fireEvent.scroll(list);
    rerender(<List lines={4} />);

    expect(list.scrollTop).toBe(500);
  });
});
