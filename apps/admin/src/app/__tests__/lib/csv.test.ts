import { escapeCsvField, rowsToCsv } from '@/app/lib/csv';

describe('escapeCsvField', () => {
  it('keeps unmatched code units distinct from replacement characters', () => {
    expect(escapeCsvField('=\ud800\ud800\udc00,\ufffd"\udfff')).toBe(
      '"\'=\ud800\ud800\udc00,\ufffd""\udfff"'
    );
  });

  it('leaves plain values untouched', () => {
    expect(escapeCsvField('hello')).toBe('hello');
  });

  it('quotes values containing a comma', () => {
    expect(escapeCsvField('a,b')).toBe('"a,b"');
  });

  it('doubles and quotes embedded quotes', () => {
    expect(escapeCsvField('say "hi"')).toBe('"say ""hi"""');
  });

  it('quotes values containing a newline', () => {
    expect(escapeCsvField('line1\nline2')).toBe('"line1\nline2"');
  });

  it('leaves an empty field untouched', () => {
    expect(escapeCsvField('')).toBe('');
  });

  it.each(['=', '+', '-', '@', '\t', '\r'])('neutralizes a leading formula trigger %j', (ch) => {
    expect(escapeCsvField(`${ch}cmd`)).toBe(`'${ch}cmd`);
  });

  it('neutralizes and then quotes a formula that also contains a comma', () => {
    expect(escapeCsvField('=HYPERLINK("x"),y')).toBe('"\'=HYPERLINK(""x""),y"');
  });

  it('does not neutralize a trigger char that is not first', () => {
    expect(escapeCsvField('a=b')).toBe('a=b');
  });
});

describe('rowsToCsv', () => {
  it('keeps the positions of missing columns, rows and headings', () => {
    const headings = new Array<string>(3);
    headings[1] = 'B';
    const fields = new Array<string | number>(3);
    fields[2] = -9;
    const rows = new Array<typeof fields>(3);
    rows[1] = fields;
    expect(rowsToCsv(headings, rows)).toBe(",B,\n\n,,'-9\n");
  });

  it('distinguishes a value removed during the read from a missing column', () => {
    const row = [0, 2];
    Object.defineProperty(row, 0, {
      configurable: true,
      get() {
        Reflect.deleteProperty(row, 0);
        return undefined;
      },
    });

    expect(rowsToCsv(['A', 'B'], [row])).toBe('A,B\nundefined,2');
    expect(rowsToCsv(['A', 'B'], [row])).toBe('A,B\n,2');
  });

  it('formats numbers in row order before reading the heading', () => {
    const visits: string[] = [];
    const headings = ['unused'];
    const values = [0, -0, 1e21, -1e-7, Number.NaN, Number.POSITIVE_INFINITY];
    Object.defineProperty(headings, 0, {
      get() {
        visits.push('heading');
        return 'Value';
      },
    });
    Object.defineProperty(values, 0, {
      get() {
        visits.push('value');
        return 2.5;
      },
    });
    expect(rowsToCsv(headings, [values])).toBe("Value\n2.5,0,1e+21,'-1e-7,NaN,Infinity");
    expect(visits).toEqual(['value', 'heading']);
  });

  it('preserves split characters in headers and cells alongside numbers and blank rows', () => {
    expect(rowsToCsv(['\udc00', 'A'], [[], ['\ud800,\n', -5], ['😀', '\0']])).toBe(
      '\udc00,A\n\n"\ud800,\n",\'-5\n😀,\0'
    );
  });

  it('emits a header-only string for no rows', () => {
    expect(rowsToCsv(['A', 'B'], [])).toBe('A,B');
  });

  it('stringifies numbers and escapes fields', () => {
    const csv = rowsToCsv(['Name', 'Count'], [['Acme, Inc', 3]]);
    expect(csv).toBe('Name,Count\n"Acme, Inc",3');
  });
});
