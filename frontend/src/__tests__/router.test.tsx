import { describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { Link, MemoryRouter, Route, Routes, useLocation } from 'react-router-dom';

vi.mock('@/api/hooks', () => ({
  ApiClientProvider: ({ children }: { children: React.ReactNode }) => <>{children}</>,
  useApiClient: () => ({}),
}));

function LocationProbe() {
  const location = useLocation();
  return <span data-testid="location">{location.pathname}</span>;
}

function RoutedApp({ to }: { to: string }) {
  return (
    <MemoryRouter initialEntries={['/']}>
      <Link to={to}>Go</Link>
      <LocationProbe />
      <Routes>
        <Route path="/" element={<p>Lobby</p>} />
        <Route path="/deckbuilder" element={<p>Deck builder</p>} />
      </Routes>
    </MemoryRouter>
  );
}

describe('react-router upgrade', () => {
  it('still routes between the app pages through a link', async () => {
    render(<RoutedApp to="/deckbuilder" />);
    await userEvent.click(screen.getByRole('link', { name: 'Go' }));
    expect(screen.getByText('Deck builder')).toBeInTheDocument();
    expect(screen.getByTestId('location')).toHaveTextContent('/deckbuilder');
  });

  it('refuses to render a link whose target leaves the app origin', () => {
    const consoleError = vi.spyOn(console, 'error').mockImplementation(() => {});
    try {
      expect(() => render(<RoutedApp to="\\outside.example" />)).toThrow('External navigation is not allowed');
    } finally {
      consoleError.mockRestore();
    }
  });
});
