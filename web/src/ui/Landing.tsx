export const GitIcon = () => (
  <svg width="14" height="14" viewBox="0 0 16 16" aria-hidden="true">
    <circle cx="4" cy="3.5" r="1.8" fill="none" stroke="currentColor" strokeWidth="1.5" />
    <circle cx="4" cy="12.5" r="1.8" fill="none" stroke="currentColor" strokeWidth="1.5" />
    <circle cx="12" cy="6" r="1.8" fill="none" stroke="currentColor" strokeWidth="1.5" />
    <path d="M4 5.3v5.4M12 7.8c0 2.6-3 2.2-8 3" fill="none" stroke="currentColor" strokeWidth="1.5" />
  </svg>
);

/** S-01. */
export function Landing() {
  return (
    <div className="bscreen">
      <div className="eyebrow">Muster</div>
      <h1>Run coding agents on your own workers</h1>
      <p className="lede">
        Chat with the communicator. It hands each task to one of your computers, and every result comes back as a pull
        request you can review.
      </p>
      <div className="row">
        <a className="btn primary" href="/api/auth/github">
          <GitIcon /> Continue with GitHub
        </a>
      </div>
      <p className="muted s">You sign in with GitHub and pick one repository. No SSH keys and no tokens to copy.</p>
      <div className="grid">
        <div className="card">
          <h3>Your computers stay yours</h3>
          <p className="muted">Each computer connects out to this website. Nothing is opened on your home network.</p>
        </div>
        <div className="card">
          <h3>One repository, one chat</h3>
          <p className="muted">Tell the communicator what you want. It shows you the plan before anything runs.</p>
        </div>
      </div>
    </div>
  );
}
