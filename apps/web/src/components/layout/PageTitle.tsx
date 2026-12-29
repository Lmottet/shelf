import { useDocumentTitle } from './use-document-title';

/** The title of a page, which names the document too, unless `documentTitle` says more. */
export function PageTitle({ children, documentTitle = children }: Readonly<{ children: string; documentTitle?: string }>) {
  useDocumentTitle(documentTitle);
  return <h1 className='text-4xl leading-[1.15] font-semibold tracking-tight wrap-anywhere'>{children}</h1>;
}
