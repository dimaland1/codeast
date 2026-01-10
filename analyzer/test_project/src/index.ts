import React from 'react';
import { useState, useEffect } from 'react';
import * as utils from './utils';
import type { Config } from './types';
import './styles.css';

const fs = require('fs');
const path = require('path');

async function loadModule() {
  const mod = await import('./dynamic-module');
  return mod;
}

export default function App() {
  return <div>Hello</div>;
}
