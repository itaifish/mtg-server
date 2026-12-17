import { afterEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/react';
import { useStickToBottom } from '../useStickToBottom';

const LIST_HEIGHT = 100;
let contentHeight = 300;
let resize: () => void = () => {};

class FakeResizeObserver {
  constructor(callback: () => void) {
    resize = callback;
  }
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

describe('useStickToBottom', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    contentHeight = 300;
  });

  it('scrolls back to the newest line when the list resizes', () => {
    vi.stubGlobal('ResizeObserver', FakeResizeObserver);
    render(<List lines={3} />);
    const list = screen.getByTestId('list');
    fakeLayout(list);

    list.scrollTop = 0;
    contentHeight = 400;
    resize();

    expect(list.scrollTop).toBe(400);
  });

  it('leaves a reader who scrolled up where they are', () => {
    vi.stubGlobal('ResizeObserver', FakeResizeObserver);
    const { rerender } = render(<List lines={3} />);
    const list = screen.getByTestId('list');
    fakeLayout(list);

    list.scrollTop = 200;
    fireEvent.scroll(list);
    list.scrollTop = 20;
    fireEvent.scroll(list);
    rerender(<List lines={4} />);
    resize();

    expect(list.scrollTop).toBe(20);
  });

  it('stays on the bottom when new lines push it away before the resize is seen', () => {
    vi.stubGlobal('ResizeObserver', FakeResizeObserver);
    render(<List lines={3} />);
    const list = screen.getByTestId('list');
    fakeLayout(list);
    list.scrollTop = 200;
    fireEvent.scroll(list);

    contentHeight = 350;
    fireEvent.scroll(list);
    resize();

    expect(list.scrollTop).toBe(350);
  });
});
