import changelog from '@root/CHANGELOG.md?raw';

type Release = {
  version: string;
  // ISO, as the changelog writes it.
  date: string;
  day: string;
};

const newest = (): Release => {
  // The heading release-please gives a release: ## [0.26.0](…) (2026-12-25)
  const heading = /^## \[(?<version>[\d.]+)\]\(\S+\) \((?<date>\d{4}-\d{2}-\d{2})\)$/m;
  const { version, date } = heading.exec(changelog)?.groups ?? {};
  if (!version || !date) {
    throw new Error('CHANGELOG.md has no release heading');
  }

  const long = new Intl.DateTimeFormat('en-GB', {
    dateStyle: 'long',
    timeZone: 'UTC',
  });

  return {
    version,
    date,
    day: long.format(new Date(date)),
  };
};

/**
The newest release in the changelog, as of the build.
*/
export const release = newest();
