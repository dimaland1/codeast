import lodash from 'lodash';
import { helper } from './helper';

const axios = require('axios');

export function doSomething() {
  return lodash.merge({}, helper());
}
