import { signInView } from '@/app/lib/native';

import SignIn from './SignIn';

export default function Auth() {
  return <SignIn view={signInView()} />;
}
